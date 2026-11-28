# Consumer rules, applied to apps that depend on this plugin.

# DeviceAiPlugin loads these builders by name so that a host app without the optional
# ML Kit script dependencies still builds. Keep their names, constructors, and build().
-keep class com.google.mlkit.vision.text.japanese.JapaneseTextRecognizerOptions$Builder {
    public <init>();
    public *** build();
}
-keep class com.google.mlkit.vision.text.chinese.ChineseTextRecognizerOptions$Builder {
    public <init>();
    public *** build();
}
-keep class com.google.mlkit.vision.text.korean.KoreanTextRecognizerOptions$Builder {
    public <init>();
    public *** build();
}
-keep class com.google.mlkit.vision.text.devanagari.DevanagariTextRecognizerOptions$Builder {
    public <init>();
    public *** build();
}
