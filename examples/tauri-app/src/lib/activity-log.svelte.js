const MAX_ENTRIES = 200;

let nextID = 0;

/** @typedef {"info" | "success" | "warning" | "error"} LogLevel */

export const activityLog = $state({
   /** @type {{ id: number, time: Date, level: LogLevel, message: string }[]} */
   entries: [],
});

/**
 * @param {string} message
 * @param {LogLevel} [level]
 */
export function log(message, level = "info") {
   nextID += 1;
   activityLog.entries = [
      { id: nextID, time: new Date(), level, message },
      ...activityLog.entries,
   ].slice(0, MAX_ENTRIES);
}

export function clearLog() {
   activityLog.entries = [];
}
