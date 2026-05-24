export type FileAccessErrorCode = 'FILE_TOO_LARGE' | 'FILE_TOO_SMALL' | 'INVALID_EXTENSION' | 'INVALID_FILE_NAME' | 'INVALID_UTF8' | 'INVALID_BASE64' | 'OPERATION_IN_PROGRESS' | 'NO_VIEW_CONTROLLER' | 'READ_FAILED' | 'WRITE_FAILED' | 'PICKER_FAILED' | 'NATIVE_ERROR';
export type FileAccessError = {
    code: FileAccessErrorCode | string;
    message: string;
};
export declare const FILE_ACCESS_ERROR_CODES: Readonly<Record<FileAccessErrorCode, FileAccessErrorCode>>;
export type SaveFileBasePayload = {
    fileName: string;
    mimeType?: string;
    title?: string;
    allowedExtensions?: string[];
    filterName?: string;
};
export type SaveFilePayload = (SaveFileBasePayload & {
    dataBase64: string;
    blob?: never;
    bytes?: never;
    text?: never;
}) | (SaveFileBasePayload & {
    blob: Blob;
    dataBase64?: never;
    bytes?: never;
    text?: never;
}) | (SaveFileBasePayload & {
    bytes: ArrayBuffer | Uint8Array;
    dataBase64?: never;
    blob?: never;
    text?: never;
}) | (SaveFileBasePayload & {
    text: string;
    dataBase64?: never;
    blob?: never;
    bytes?: never;
});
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
export declare const arrayBufferToBase64: (buffer: ArrayBuffer | Uint8Array) => string;
export declare const base64ToUint8Array: (dataBase64: string) => Uint8Array;
export declare const base64ToBlob: (dataBase64: string, mimeType?: string) => Blob;
export declare const saveFile: (payload: SaveFilePayload) => Promise<void>;
export declare const openFile: (options?: OpenFileOptions) => Promise<OpenFileResult | null>;
export declare const openFiles: (options?: OpenFileOptions) => Promise<OpenFileResult[] | null>;
export declare const saveTextFile: (payload: SaveFilePayload) => Promise<void>;
export declare const openTextFile: (options?: OpenFileOptions) => Promise<OpenTextFileResult | null>;
export declare const openTextFiles: (options?: OpenFileOptions) => Promise<OpenTextFileResult[] | null>;
export declare const isFileAccessErrorCode: (error: unknown, code: FileAccessErrorCode) => error is FileAccessError;
export declare const isFileTooLargeError: (error: unknown) => error is FileAccessError;
export declare const isFileTooSmallError: (error: unknown) => error is FileAccessError;
export declare const isInvalidExtensionError: (error: unknown) => error is FileAccessError;
export declare const isOperationInProgressError: (error: unknown) => error is FileAccessError;
