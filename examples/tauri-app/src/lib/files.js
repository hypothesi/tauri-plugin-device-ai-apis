/**
 * Read a Blob or File as a data URL.
 *
 * @param {Blob} blob
 * @returns {Promise<string>}
 */
export function blobToDataURL(blob) {
   return new Promise((resolve, reject) => {
      const reader = new FileReader();

      reader.onload = () => {
         if (typeof reader.result === "string") {
            resolve(reader.result);
            return;
         }

         reject(new Error("Could not read the file as a data URL."));
      };
      reader.onerror = () => {
         reject(reader.error ?? new Error("Could not read the file."));
      };
      reader.readAsDataURL(blob);
   });
}

/**
 * Strip the `data:...;base64,` prefix the plugin does not accept.
 *
 * @param {string} dataURL
 * @returns {string}
 */
export function dataURLToBase64(dataURL) {
   return dataURL.slice(dataURL.indexOf(",") + 1);
}

/**
 * @param {Blob} blob
 * @returns {Promise<string>}
 */
export async function blobToBase64(blob) {
   return dataURLToBase64(await blobToDataURL(blob));
}

/**
 * @param {string} fileName A file in `public/samples/`.
 * @returns {Promise<Blob>}
 */
export async function fetchSample(fileName) {
   const response = await fetch(`/samples/${fileName}`);

   if (!response.ok) {
      throw new Error(`Could not load the sample ${fileName} (HTTP ${response.status}).`);
   }

   return response.blob();
}
