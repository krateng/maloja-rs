export function takeDroppedFile(input, event) {

    const fileList = event.dataTransfer?.files;
    const file = fileList?.[0];
    if (!file) {
        console.warn("No file found! Are you attempting drag&drop into a Flatpak browser?");
        return false;
    }
    const dt = new DataTransfer();
    dt.items.add(file);
    input.files = dt.files;
    return true;
}

export function submitForm(el) {
    const form = el instanceof HTMLFormElement ? el : el.form;
    form?.requestSubmit();
}
