//! The language model, with FoundationModels through the Swift bridge.

use crate::models::{
    LlmAvailability, LlmGenerateOptions, LlmGenerateResult, LlmModelInfo, LlmRewriteOptions,
    LlmRewriteResult, LlmSessionId, LlmSessionOptions, LlmStreamEvent, LlmSummarizeOptions,
    LlmSummarizeResult,
};
use crate::{Error, Result};

pub use llm_ffi::{
    llm_check_availability, llm_create_session, llm_destroy_session, llm_generate,
    llm_generate_stream, llm_get_model_info, llm_session_send, llm_session_send_stream,
};

pub fn llm_summarize(options: LlmSummarizeOptions) -> Result<LlmSummarizeResult> {
    let prompt = format!(
        "Summarize the following text concisely:\n\n{}",
        options.text
    );
    let gen_options = LlmGenerateOptions::new(prompt)
        .system_prompt(
            "You are a text summarization assistant. Provide concise, accurate summaries.",
        )
        .temperature(0.3)
        .max_tokens(512);
    let result = llm_generate(gen_options)?;
    Ok(LlmSummarizeResult {
        summary: result.content,
        model: result.model,
    })
}

pub fn llm_rewrite(options: LlmRewriteOptions) -> Result<LlmRewriteResult> {
    let tone_instruction = match options.tone {
        Some(crate::models::LlmRewriteTone::Casual) => "in a casual, friendly tone",
        Some(crate::models::LlmRewriteTone::Formal) => "in a formal, professional tone",
        Some(crate::models::LlmRewriteTone::Professional) => "in a polished, professional tone",
        None => "improving clarity and style",
    };
    let prompt = format!(
        "Rewrite the following text {tone_instruction}:\n\n{}",
        options.text
    );
    let gen_options = LlmGenerateOptions::new(prompt)
        .system_prompt(
            "You are a text rewriting assistant. Rewrite the text as instructed, preserving the original meaning.",
        )
        .temperature(0.5)
        .max_tokens(1024);
    let result = llm_generate(gen_options)?;
    Ok(LlmRewriteResult {
        rewritten_text: result.content,
        model: result.model,
    })
}

#[cfg(has_llm_bridge)]
mod llm_ffi {
    use super::*;
    use crate::macos::swift_json;
    use std::ffi::{CStr, CString};
    use std::os::raw::{c_char, c_void};

    type StreamHandler = dyn FnMut(LlmStreamEvent) -> Result<()>;
    type StreamCallback = extern "C" fn(*mut c_void, *const c_char) -> i32;

    const CONTINUE_STREAM: i32 = 0;
    const STOP_STREAM: i32 = 1;

    struct StreamContext {
        on_event: Box<StreamHandler>,
        error: Option<Error>,
    }

    extern "C" {
        fn swift_llm_check_availability() -> *mut c_char;
        fn swift_llm_get_model_info() -> *mut c_char;
        fn swift_llm_generate(options_json: *const c_char) -> *mut c_char;
        fn swift_llm_generate_stream(
            options_json: *const c_char,
            context: *mut c_void,
            callback: StreamCallback,
        ) -> *mut c_char;
        fn swift_llm_create_session(options_json: *const c_char) -> *mut c_char;
        fn swift_llm_session_send(session_id: *const c_char, message: *const c_char)
            -> *mut c_char;
        fn swift_llm_session_send_stream(
            session_id: *const c_char,
            message: *const c_char,
            context: *mut c_void,
            callback: StreamCallback,
        ) -> *mut c_char;
        fn swift_llm_destroy_session(session_id: *const c_char) -> i32;
        fn swift_llm_free_string(ptr: *mut c_char);
    }

    fn generation_failed(message: String) -> Error {
        Error::LlmGenerationFailed { message }
    }

    fn take_string(ptr: *mut c_char) -> Option<String> {
        unsafe { swift_json::take_string(ptr, swift_llm_free_string) }
    }

    /// Parse a JSON string returned from Swift FFI, freeing the C string.
    fn parse_swift_json<T: serde::de::DeserializeOwned>(ptr: *mut c_char) -> Result<T> {
        let json = take_string(ptr)
            .ok_or_else(|| generation_failed("Swift FFI returned null".to_string()))?;
        swift_json::parse(&json, generation_failed)
    }

    fn to_json_c_string<T: serde::Serialize>(value: &T) -> Result<CString> {
        let json = serde_json::to_string(value)
            .map_err(|e| generation_failed(format!("Failed to serialize options: {e}")))?;
        CString::new(json).map_err(|e| Error::InvalidArgument {
            message: format!("Invalid options string: {e}"),
        })
    }

    fn to_c_string(value: String, what: &str) -> Result<CString> {
        CString::new(value).map_err(|e| Error::InvalidArgument {
            message: format!("Invalid {what}: {e}"),
        })
    }

    /// Called by Swift for each event, one call at a time (the bridge serializes them).
    /// Returns `STOP_STREAM` once the handler failed or the bridge sent an event this crate
    /// cannot parse; Swift then ends the generation and does not call again.
    extern "C" fn on_stream_event(ctx: *mut c_void, json: *const c_char) -> i32 {
        if json.is_null() || ctx.is_null() {
            return STOP_STREAM;
        }

        let context = unsafe { &mut *(ctx as *mut StreamContext) };
        if context.error.is_some() {
            return STOP_STREAM;
        }

        let json_str = unsafe { CStr::from_ptr(json).to_string_lossy() };
        let result = serde_json::from_str::<LlmStreamEvent>(&json_str)
            .map_err(|e| {
                generation_failed(format!(
                    "Swift bridge sent an invalid stream event ({e}): {json_str}"
                ))
            })
            .and_then(|event| (context.on_event)(event));

        match result {
            Ok(()) => CONTINUE_STREAM,
            Err(error) => {
                context.error = Some(error);
                STOP_STREAM
            }
        }
    }

    fn new_stream_context<F>(on_event: F) -> Box<StreamContext>
    where
        F: FnMut(LlmStreamEvent) -> Result<()> + 'static,
    {
        Box::new(StreamContext {
            on_event: Box::new(on_event),
            error: None,
        })
    }

    fn run_stream<F>(
        on_event: F,
        start: impl FnOnce(*mut c_void, StreamCallback) -> *mut c_char,
    ) -> Result<()>
    where
        F: FnMut(LlmStreamEvent) -> Result<()> + 'static,
    {
        let mut context = new_stream_context(on_event);
        let ctx = (&mut *context) as *mut StreamContext as *mut c_void;
        let failure = take_string(start(ctx, on_stream_event));
        finish_stream(&mut context, failure)
    }

    /// Turn the outcome of a streaming bridge call into the stream's result.
    ///
    /// A bridge failure is sent to the handler as an `Error` event and returned typed. A
    /// handler failure is returned as is, without another call to the handler.
    fn finish_stream(context: &mut StreamContext, failure: Option<String>) -> Result<()> {
        if let Some(error) = context.error.take() {
            return Err(error);
        }
        let Some(json) = failure else {
            return Ok(());
        };
        let error = swift_json::error_from(&json).unwrap_or_else(|| {
            generation_failed(format!("Swift bridge sent an invalid error: {json}"))
        });
        // The bridge failure is the cause; a handler that also fails to receive it must not
        // replace it.
        let _ = (context.on_event)(LlmStreamEvent::Error {
            message: error.to_string(),
        });
        Err(error)
    }

    pub fn llm_check_availability() -> Result<LlmAvailability> {
        parse_swift_json(unsafe { swift_llm_check_availability() })
    }

    pub fn llm_get_model_info() -> Result<LlmModelInfo> {
        parse_swift_json(unsafe { swift_llm_get_model_info() })
    }

    pub fn llm_generate(options: LlmGenerateOptions) -> Result<LlmGenerateResult> {
        let c_json = to_json_c_string(&options)?;
        parse_swift_json(unsafe { swift_llm_generate(c_json.as_ptr()) })
    }

    pub fn llm_generate_stream<F>(options: LlmGenerateOptions, on_event: F) -> Result<()>
    where
        F: FnMut(LlmStreamEvent) -> Result<()> + 'static,
    {
        let c_json = to_json_c_string(&options)?;
        run_stream(on_event, |ctx, callback| unsafe {
            swift_llm_generate_stream(c_json.as_ptr(), ctx, callback)
        })
    }

    pub fn llm_create_session(options: LlmSessionOptions) -> Result<LlmSessionId> {
        let c_json = to_json_c_string(&options)?;
        parse_swift_json(unsafe { swift_llm_create_session(c_json.as_ptr()) })
    }

    pub fn llm_session_send(
        session_id: LlmSessionId,
        message: String,
    ) -> Result<LlmGenerateResult> {
        let c_session = to_c_string(session_id, "session ID")?;
        let c_message = to_c_string(message, "message")?;
        parse_swift_json(unsafe { swift_llm_session_send(c_session.as_ptr(), c_message.as_ptr()) })
    }

    pub fn llm_session_send_stream<F>(
        session_id: LlmSessionId,
        message: String,
        on_event: F,
    ) -> Result<()>
    where
        F: FnMut(LlmStreamEvent) -> Result<()> + 'static,
    {
        let c_session = to_c_string(session_id, "session ID")?;
        let c_message = to_c_string(message, "message")?;
        run_stream(on_event, |ctx, callback| unsafe {
            swift_llm_session_send_stream(c_session.as_ptr(), c_message.as_ptr(), ctx, callback)
        })
    }

    pub fn llm_destroy_session(session_id: LlmSessionId) -> Result<()> {
        let c_session = to_c_string(session_id.clone(), "session ID")?;
        if unsafe { swift_llm_destroy_session(c_session.as_ptr()) } == 0 {
            Ok(())
        } else {
            Err(Error::LlmSessionNotFound { session_id })
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::cell::RefCell;
        use std::rc::Rc;

        fn recording_context() -> (Box<StreamContext>, Rc<RefCell<Vec<LlmStreamEvent>>>) {
            let events = Rc::new(RefCell::new(Vec::new()));
            let sink = Rc::clone(&events);
            let context = new_stream_context(move |event| {
                sink.borrow_mut().push(event);
                Ok(())
            });
            (context, events)
        }

        #[test]
        fn invalid_stream_event_fails_the_stream() {
            let (mut context, events) = recording_context();
            let ctx = (&mut *context) as *mut StreamContext as *mut c_void;

            let status = on_stream_event(ctx, c"{\"type\":\"toolCall\",\"tool_call\":{}}".as_ptr());
            let result = finish_stream(&mut context, None);

            assert_eq!(status, STOP_STREAM);
            assert!(events.borrow().is_empty());
            assert!(
                matches!(result, Err(Error::LlmGenerationFailed { message }) if message.contains("invalid stream event"))
            );
        }

        #[test]
        fn bridge_failure_keeps_its_error_type() {
            let (mut context, events) = recording_context();
            let failure = r#"{"error":"Context window exceeded","code":"LLM_CONTEXT_EXCEEDED"}"#;

            let result = finish_stream(&mut context, Some(failure.to_string()));

            assert!(matches!(result, Err(Error::LlmContextExceeded { .. })));
            assert!(
                matches!(&events.borrow()[..], [LlmStreamEvent::Error { message }] if message.contains("Context window exceeded"))
            );
        }
    }
}

/// Used when the Swift bridge did not compile; see build.rs.
#[cfg(not(has_llm_bridge))]
mod llm_ffi {
    use super::*;

    const UNAVAILABLE_REASON: &str =
        "FoundationModels bridge not built (requires the macOS 26 SDK)";

    fn unavailable() -> Error {
        Error::LlmNotAvailable {
            reason: UNAVAILABLE_REASON.to_string(),
        }
    }

    pub fn llm_check_availability() -> Result<LlmAvailability> {
        Ok(LlmAvailability {
            available: false,
            reason: Some(UNAVAILABLE_REASON.to_string()),
        })
    }

    pub fn llm_get_model_info() -> Result<LlmModelInfo> {
        Err(unavailable())
    }

    pub fn llm_generate(_options: LlmGenerateOptions) -> Result<LlmGenerateResult> {
        Err(unavailable())
    }

    pub fn llm_generate_stream<F>(_options: LlmGenerateOptions, _on_event: F) -> Result<()>
    where
        F: FnMut(LlmStreamEvent) -> Result<()> + 'static,
    {
        Err(unavailable())
    }

    pub fn llm_create_session(_options: LlmSessionOptions) -> Result<LlmSessionId> {
        Err(unavailable())
    }

    pub fn llm_session_send(
        _session_id: LlmSessionId,
        _message: String,
    ) -> Result<LlmGenerateResult> {
        Err(unavailable())
    }

    pub fn llm_session_send_stream<F>(
        _session_id: LlmSessionId,
        _message: String,
        _on_event: F,
    ) -> Result<()>
    where
        F: FnMut(LlmStreamEvent) -> Result<()> + 'static,
    {
        Err(unavailable())
    }

    pub fn llm_destroy_session(_session_id: LlmSessionId) -> Result<()> {
        Err(unavailable())
    }
}
