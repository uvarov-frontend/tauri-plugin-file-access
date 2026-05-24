import { invoke } from '@tauri-apps/api/core';
export const FILE_ACCESS_ERROR_CODES = Object.freeze({
    FILE_TOO_LARGE: 'FILE_TOO_LARGE',
    FILE_TOO_SMALL: 'FILE_TOO_SMALL',
    INVALID_EXTENSION: 'INVALID_EXTENSION',
    INVALID_FILE_NAME: 'INVALID_FILE_NAME',
    INVALID_UTF8: 'INVALID_UTF8',
    INVALID_BASE64: 'INVALID_BASE64',
    OPERATION_IN_PROGRESS: 'OPERATION_IN_PROGRESS',
    NO_VIEW_CONTROLLER: 'NO_VIEW_CONTROLLER',
    READ_FAILED: 'READ_FAILED',
    WRITE_FAILED: 'WRITE_FAILED',
    PICKER_FAILED: 'PICKER_FAILED',
    NATIVE_ERROR: 'NATIVE_ERROR',
});
const call = async (command, payload) => {
    return await invoke(`plugin:file-access|${command}`, payload);
};
export const arrayBufferToBase64 = (buffer) => {
    const bytes = buffer instanceof Uint8Array ? buffer : new Uint8Array(buffer);
    let binary = '';
    const chunkSize = 0x8000;
    for (let i = 0; i < bytes.length; i += chunkSize) {
        binary += String.fromCharCode(...bytes.subarray(i, i + chunkSize));
    }
    return btoa(binary);
};
export const base64ToUint8Array = (dataBase64) => {
    const binary = atob(dataBase64);
    const bytes = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i += 1) {
        bytes[i] = binary.charCodeAt(i);
    }
    return bytes;
};
export const base64ToBlob = (dataBase64, mimeType = 'application/octet-stream') => {
    const bytes = base64ToUint8Array(dataBase64);
    return new Blob([bytes.buffer], { type: mimeType });
};
const resolveDataBase64 = async (payload) => {
    if ('dataBase64' in payload && payload.dataBase64 !== undefined)
        return payload.dataBase64;
    if ('blob' in payload && payload.blob !== undefined)
        return arrayBufferToBase64(await payload.blob.arrayBuffer());
    if ('bytes' in payload && payload.bytes !== undefined)
        return arrayBufferToBase64(payload.bytes);
    if ('text' in payload && payload.text !== undefined)
        return arrayBufferToBase64(new TextEncoder().encode(payload.text));
    throw new TypeError('saveFile requires dataBase64, blob, bytes, or text');
};
export const saveFile = async (payload) => {
    await call('save_file', {
        fileName: payload.fileName,
        dataBase64: await resolveDataBase64(payload),
        mimeType: payload.mimeType,
        title: payload.title,
        allowedExtensions: payload.allowedExtensions,
        filterName: payload.filterName,
    });
};
export const openFile = async (options = {}) => {
    return await call('open_file', options);
};
export const openFiles = async (options = {}) => {
    return await call('open_files', options);
};
export const saveTextFile = async (payload) => {
    await saveFile({
        mimeType: 'text/plain',
        allowedExtensions: ['txt'],
        filterName: 'Text files',
        ...payload,
    });
};
const decodeUtf8 = (dataBase64) => {
    try {
        return new TextDecoder('utf-8', { fatal: true }).decode(base64ToUint8Array(dataBase64));
    }
    catch {
        throw {
            code: FILE_ACCESS_ERROR_CODES.INVALID_UTF8,
            message: 'Selected file is not valid UTF-8',
        };
    }
};
export const openTextFile = async (options = {}) => {
    const result = await openFile({
        mimeType: 'text/plain',
        allowedExtensions: ['txt'],
        filterName: 'Text files',
        ...options,
    });
    if (result === null)
        return null;
    return {
        content: decodeUtf8(result.dataBase64),
        byteSize: result.byteSize,
        fileName: result.fileName,
    };
};
export const openTextFiles = async (options = {}) => {
    const results = await openFiles({
        mimeType: 'text/plain',
        allowedExtensions: ['txt'],
        filterName: 'Text files',
        ...options,
    });
    if (results === null)
        return null;
    return results.map((result) => ({
        content: decodeUtf8(result.dataBase64),
        byteSize: result.byteSize,
        fileName: result.fileName,
    }));
};
export const isFileAccessErrorCode = (error, code) => {
    if (typeof error !== 'object' || error === null)
        return false;
    return error.code === code;
};
export const isFileTooLargeError = (error) => isFileAccessErrorCode(error, FILE_ACCESS_ERROR_CODES.FILE_TOO_LARGE);
export const isFileTooSmallError = (error) => isFileAccessErrorCode(error, FILE_ACCESS_ERROR_CODES.FILE_TOO_SMALL);
export const isInvalidExtensionError = (error) => isFileAccessErrorCode(error, FILE_ACCESS_ERROR_CODES.INVALID_EXTENSION);
export const isOperationInProgressError = (error) => isFileAccessErrorCode(error, FILE_ACCESS_ERROR_CODES.OPERATION_IN_PROGRESS);
