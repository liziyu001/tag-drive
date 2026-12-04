export function protectComposition(event: KeyboardEvent) {
  // Windows IMEs can report 229 on the Enter key that finishes composition.
  if (event.key === 'Enter' && (event.isComposing || event.keyCode === 229)) {
    event.preventDefault();
  }
}
