let nextID = 0;

export const status = $state({
   /** @type {{ id: number, label: string }[]} */
   tasks: [],
   announcement: "",
});

/**
 * Register a running operation so the global status shows it until the returned
 * function is called. Each operation ends only its own entry, so a fast call that
 * finishes does not hide a slower one (for example an open microphone session).
 *
 * @param {string} label
 * @returns {() => void}
 */
export function beginTask(label) {
   nextID += 1;

   const id = nextID;

   status.tasks = [...status.tasks, { id, label }];

   return () => {
      status.tasks = status.tasks.filter((task) => {
         return task.id !== id;
      });
   };
}

/**
 * Send a message to the screen-reader live region.
 *
 * @param {string} message
 */
export function announce(message) {
   status.announcement = message;
}
