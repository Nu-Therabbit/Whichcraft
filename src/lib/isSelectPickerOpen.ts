/** Customizable native selects keep their picker open during the Escape keydown. */
export function isSelectPickerOpen() {
  return Boolean(
    globalThis.CSS?.supports?.("selector(select:open)") && document.querySelector("select:open"),
  );
}
