# tauri-plugin-file-access

Native file import/export for Tauri applications.

`tauri-plugin-file-access` gives you one JavaScript API over native file access on all platforms:

- Desktop: native save/open dialogs via [rfd](https://github.com/PolyMeilex/rfd)
- Android: `ACTION_SEND` share sheet for export, `ACTION_GET_CONTENT` picker for import
- iOS: `UIActivityViewController` for export, `UIDocumentPickerViewController` for import

| Platform | Supported |
| -------- | --------- |
| Linux    | ✓         |
| Windows  | ✓         |
| macOS    | ✓         |
| Android  | ✓         |
| iOS      | ✓         |

## Install

_This plugin requires a Rust version of at least **1.77.2**._

Install the core plugin in `src-tauri/Cargo.toml`:

```toml
[dependencies]
tauri-plugin-file-access = "1"
# or from Git:
tauri-plugin-file-access = { git = "https://github.com/uvarov-frontend/tauri-plugin-file-access", tag = "v1.0.0" }
```

Install the JavaScript guest bindings:

```sh
pnpm add tauri-plugin-file-access-api
# or
npm add tauri-plugin-file-access-api
# or
yarn add tauri-plugin-file-access-api
```

## Setting up

### 1. Register the plugin in Rust

`src-tauri/src/lib.rs`

```rust
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_file_access::init())
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

### 2. Enable permissions in capability

Add plugin permissions to your capability file (example: `src-tauri/capabilities/default.json`):

```json
{
  "identifier": "default",
  "description": "Default capability",
  "windows": ["main"],
  "permissions": [
    "core:default",
    "file-access:default"
  ]
}
```

`file-access:default` includes:

- `allow-save-file`
- `allow-open-file`
- `allow-open-files`

### 3. Platform notes

Android:

- Requires Android 7.0+ (API 24).
- Does not require storage permissions.
- Export writes a temporary cache file and opens a share sheet; the cache directory is cleared before each new export.
- Declares its own `FileProvider` with the `${applicationId}.fileaccess.fileprovider` authority.

iOS:

- Requires iOS 14.0+.
- Does not require file-system entitlements for user-selected documents.
- Import uses `asCopy: true` in the document picker.
- Picker content types are resolved from `allowedExtensions` first, then `mimeType`, then `public.data`.

Desktop:

- Uses native file dialogs via [rfd](https://github.com/PolyMeilex/rfd).
- Linux requires GTK 3 (`libgtk-3-dev`) or a running XDG portal (e.g. GNOME portal, KDE portal).
- Save cancellation resolves successfully without writing a file.
- Open cancellation returns `null`.

## Configuration

This plugin does not require plugin-specific `tauri.conf.json > plugins.file-access` configuration.

## Usage

```ts
import {
  saveFile,
  openFile,
  openFiles,
  saveTextFile,
  openTextFile,
  openTextFiles,
  isFileTooLargeError,
  FILE_ACCESS_ERROR_CODES
} from "tauri-plugin-file-access-api";

// Export a file
await saveFile({
  fileName: "data.json",
  text: JSON.stringify({ hello: "world" }, null, 2),
  mimeType: "application/json",
  allowedExtensions: ["json"],
  filterName: "JSON files"
});

// Import a single file
const result = await openFile({
  maxBytes: 512 * 1024,
  allowedExtensions: ["json"],
  mimeType: "application/json",
  filterName: "JSON files"
});
if (result) {
  console.log(result.fileName, result.byteSize, result.dataBase64);
}

// Import multiple files
const files = await openFiles({ allowedExtensions: ["json"] });
if (files) {
  for (const file of files) {
    console.log(file.fileName, file.byteSize);
  }
}

// Text convenience API
await saveTextFile({ fileName: "words.txt", text: "hello\nworld\n" });

const text = await openTextFile({ minBytes: 1, maxBytes: 150 * 1024 });
if (text) {
  console.log(text.content, text.fileName);
}

const texts = await openTextFiles({ maxBytes: 150 * 1024 });
if (texts) {
  for (const file of texts) {
    console.log(file.fileName, file.content);
  }
}
```

## JavaScript API

Types:

```ts
export type FileAccessError = {
  code: FileAccessErrorCode | string;
  message: string;
};

export type OpenFileOptions = {
  minBytes?: number;
  maxBytes?: number;
  allowedExtensions?: string[];
  mimeType?: string;
  filterName?: string;
};

export type OpenFileResult = {
  dataBase64: string;
  byteSize: number;
  fileName?: string | null;
};

export type OpenTextFileResult = {
  content: string;
  byteSize: number;
  fileName?: string | null;
};

// SaveFilePayload accepts one of: text, blob, bytes, or dataBase64
export type SaveFilePayload = {
  fileName: string;
  mimeType?: string;
  title?: string;
  allowedExtensions?: string[];
  filterName?: string;
} & (
  | { text: string }
  | { blob: Blob }
  | { bytes: ArrayBuffer | Uint8Array }
  | { dataBase64: string }
);
```

Commands:

- `saveFile(payload: SaveFilePayload): Promise<void>`
- `openFile(options?: OpenFileOptions): Promise<OpenFileResult | null>`
- `openFiles(options?: OpenFileOptions): Promise<OpenFileResult[] | null>`

Text convenience wrappers (default to `mimeType: "text/plain"`, `allowedExtensions: ["txt"]`):

- `saveTextFile(payload: SaveFilePayload): Promise<void>`
- `openTextFile(options?: OpenFileOptions): Promise<OpenTextFileResult | null>`
- `openTextFiles(options?: OpenFileOptions): Promise<OpenTextFileResult[] | null>`

`openTextFile` and `openTextFiles` decode base64 content to a UTF-8 string and throw `INVALID_UTF8` if the file is not valid UTF-8.

Helpers:

- `arrayBufferToBase64(buffer: ArrayBuffer | Uint8Array): string`
- `base64ToUint8Array(dataBase64: string): Uint8Array`
- `base64ToBlob(dataBase64: string, mimeType?: string): Blob`
- `isFileAccessErrorCode(error: unknown, code: FileAccessErrorCode): boolean`
- `isFileTooLargeError(error: unknown): boolean`
- `isFileTooSmallError(error: unknown): boolean`
- `isInvalidExtensionError(error: unknown): boolean`
- `isOperationInProgressError(error: unknown): boolean`

Errors:

Errors are structured objects:

```ts
type FileAccessError = { code: string; message: string };
```

Stable error codes: `FILE_TOO_LARGE`, `FILE_TOO_SMALL`, `INVALID_EXTENSION`, `INVALID_FILE_NAME`, `INVALID_UTF8`, `INVALID_BASE64`, `OPERATION_IN_PROGRESS`, `NO_VIEW_CONTROLLER`, `READ_FAILED`, `WRITE_FAILED`, `PICKER_FAILED`, `NATIVE_ERROR`.

Use `FILE_ACCESS_ERROR_CODES` and `isFileAccessErrorCode(error, code)` instead of string matching.

Raw Tauri commands (if you bypass the guest package):

- `plugin:file-access|save_file`
- `plugin:file-access|open_file`
- `plugin:file-access|open_files`

## Notice

This plugin was fully developed with the help of AI.

## License

MIT or Apache-2.0, where applicable.
