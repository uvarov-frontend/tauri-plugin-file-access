use tauri::{
    plugin::{Builder, TauriPlugin},
    Manager, Runtime,
};

#[cfg(desktop)]
use std::marker::PhantomData;

use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
#[cfg(mobile)]
use tauri::plugin::PluginHandle;

const FILE_TOO_LARGE_ERROR: &str = "FILE_TOO_LARGE";
const FILE_TOO_SMALL_ERROR: &str = "FILE_TOO_SMALL";
const INVALID_EXTENSION_ERROR: &str = "INVALID_EXTENSION";
const INVALID_FILE_NAME_ERROR: &str = "INVALID_FILE_NAME";
const INVALID_BASE64_ERROR: &str = "INVALID_BASE64";
const READ_FAILED_ERROR: &str = "READ_FAILED";
const WRITE_FAILED_ERROR: &str = "WRITE_FAILED";

#[cfg(target_os = "ios")]
tauri::ios_plugin_binding!(init_plugin_file_access);

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveFileOptions {
    pub mime_type: Option<String>,
    pub title: Option<String>,
    #[serde(default)]
    pub allowed_extensions: Vec<String>,
    pub filter_name: Option<String>,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenFileOptions {
    pub min_bytes: Option<usize>,
    pub max_bytes: Option<usize>,
    #[serde(default)]
    pub allowed_extensions: Vec<String>,
    pub mime_type: Option<String>,
    pub filter_name: Option<String>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenFileResult {
    pub data_base64: String,
    pub byte_size: usize,
    pub file_name: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileAccessError {
    pub code: String,
    pub message: String,
}

impl FileAccessError {
    fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }

    #[cfg(mobile)]
    fn native(message: impl Into<String>) -> Self {
        let message = message.into();
        let code = match message.as_str() {
            FILE_TOO_LARGE_ERROR => FILE_TOO_LARGE_ERROR,
            FILE_TOO_SMALL_ERROR => FILE_TOO_SMALL_ERROR,
            INVALID_EXTENSION_ERROR => INVALID_EXTENSION_ERROR,
            INVALID_FILE_NAME_ERROR => INVALID_FILE_NAME_ERROR,
            INVALID_BASE64_ERROR => INVALID_BASE64_ERROR,
            "OPERATION_IN_PROGRESS" => "OPERATION_IN_PROGRESS",
            "NO_VIEW_CONTROLLER" => "NO_VIEW_CONTROLLER",
            READ_FAILED_ERROR => READ_FAILED_ERROR,
            WRITE_FAILED_ERROR => WRITE_FAILED_ERROR,
            "PICKER_FAILED" => "PICKER_FAILED",
            _ => "NATIVE_ERROR",
        };
        Self::new(code, message)
    }
}

#[cfg(mobile)]
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SaveFilePayload<'a> {
    file_name: &'a str,
    data_base64: &'a str,
    mime_type: Option<String>,
    title: Option<String>,
    allowed_extensions: Vec<String>,
}

#[cfg(mobile)]
#[derive(Deserialize)]
struct NativeOpenFileResult {
    #[serde(rename = "dataBase64")]
    data_base64: Option<String>,
    #[serde(rename = "byteSize")]
    byte_size: Option<usize>,
    #[serde(rename = "fileName")]
    file_name: Option<String>,
}

#[cfg(mobile)]
#[derive(Deserialize)]
struct NativeOpenFilesResult {
    files: Option<Vec<NativeOpenFileResult>>,
}

#[cfg(mobile)]
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OpenFilePayload {
    min_bytes: Option<usize>,
    max_bytes: Option<usize>,
    allowed_extensions: Vec<String>,
    mime_type: Option<String>,
    filter_name: Option<String>,
}

fn validate_file_name(file_name: &str) -> Result<&str, FileAccessError> {
    let is_valid = !file_name.is_empty()
        && !file_name.contains('/')
        && !file_name.contains('\\')
        && !file_name.contains("..")
        && !file_name.chars().any(char::is_control);

    if is_valid {
        Ok(file_name)
    } else {
        Err(FileAccessError::new(
            INVALID_FILE_NAME_ERROR,
            "Invalid file name",
        ))
    }
}

fn normalized_extensions(extensions: &[String]) -> Vec<String> {
    extensions
        .iter()
        .map(|ext| ext.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|ext| !ext.is_empty())
        .collect()
}

fn validate_extension(
    file_name: Option<&str>,
    extensions: &[String],
) -> Result<(), FileAccessError> {
    let extensions = normalized_extensions(extensions);
    if extensions.is_empty() {
        return Ok(());
    }

    let Some(file_name) = file_name else {
        return Err(FileAccessError::new(
            INVALID_EXTENSION_ERROR,
            "Selected file has no file name",
        ));
    };

    let file_ext = file_name
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase());

    if file_ext
        .as_deref()
        .is_some_and(|file_ext| extensions.iter().any(|ext| ext == file_ext))
    {
        Ok(())
    } else {
        Err(FileAccessError::new(
            INVALID_EXTENSION_ERROR,
            "Selected file extension is not allowed",
        ))
    }
}

fn validate_size(byte_size: usize, options: &OpenFileOptions) -> Result<(), FileAccessError> {
    if options
        .max_bytes
        .is_some_and(|max_bytes| byte_size > max_bytes)
    {
        return Err(FileAccessError::new(
            FILE_TOO_LARGE_ERROR,
            "Selected file is too large",
        ));
    }

    if options
        .min_bytes
        .is_some_and(|min_bytes| byte_size < min_bytes)
    {
        return Err(FileAccessError::new(
            FILE_TOO_SMALL_ERROR,
            "Selected file is too small",
        ));
    }

    Ok(())
}

fn decode_base64(data_base64: &str) -> Result<Vec<u8>, FileAccessError> {
    STANDARD
        .decode(data_base64)
        .map_err(|_| FileAccessError::new(INVALID_BASE64_ERROR, "Failed to decode base64 data"))
}

#[cfg(mobile)]
pub struct FileAccess<R: Runtime>(PluginHandle<R>);

#[cfg(mobile)]
impl<R: Runtime> FileAccess<R> {
    pub async fn save_file(
        &self,
        file_name: &str,
        data_base64: &str,
        options: SaveFileOptions,
    ) -> Result<(), FileAccessError> {
        self.0
            .run_mobile_plugin(
                "saveFile",
                SaveFilePayload {
                    file_name,
                    data_base64,
                    mime_type: options.mime_type,
                    title: options.title,
                    allowed_extensions: options.allowed_extensions,
                },
            )
            .map_err(|e| FileAccessError::native(e.to_string()))
    }

    pub async fn open_file(
        &self,
        options: OpenFileOptions,
    ) -> Result<Option<OpenFileResult>, FileAccessError> {
        self.0
            .run_mobile_plugin::<NativeOpenFileResult>(
                "openFile",
                OpenFilePayload {
                    min_bytes: options.min_bytes,
                    max_bytes: options.max_bytes,
                    allowed_extensions: options.allowed_extensions.clone(),
                    mime_type: options.mime_type.clone(),
                    filter_name: options.filter_name.clone(),
                },
            )
            .map_err(|e| FileAccessError::native(e.to_string()))
            .and_then(|r| {
                r.data_base64
                    .map(|data_base64| {
                        let byte_size = r.byte_size.unwrap_or_else(|| {
                            decode_base64(&data_base64)
                                .map(|bytes| bytes.len())
                                .unwrap_or_default()
                        });
                        validate_extension(r.file_name.as_deref(), &options.allowed_extensions)?;
                        validate_size(byte_size, &options)?;
                        Ok(OpenFileResult {
                            data_base64,
                            byte_size,
                            file_name: r.file_name,
                        })
                    })
                    .transpose()
            })
    }

    pub async fn open_files(
        &self,
        options: OpenFileOptions,
    ) -> Result<Option<Vec<OpenFileResult>>, FileAccessError> {
        self.0
            .run_mobile_plugin::<NativeOpenFilesResult>(
                "openFiles",
                OpenFilePayload {
                    min_bytes: options.min_bytes,
                    max_bytes: options.max_bytes,
                    allowed_extensions: options.allowed_extensions.clone(),
                    mime_type: options.mime_type.clone(),
                    filter_name: options.filter_name.clone(),
                },
            )
            .map_err(|e| FileAccessError::native(e.to_string()))
            .and_then(|r| {
                r.files
                    .map(|files| {
                        files
                            .into_iter()
                            .map(|f| {
                                let data_base64 = f.data_base64.ok_or_else(|| {
                                    FileAccessError::new(READ_FAILED_ERROR, "File returned no data")
                                })?;
                                let byte_size = f.byte_size.unwrap_or_else(|| {
                                    decode_base64(&data_base64)
                                        .map(|b| b.len())
                                        .unwrap_or_default()
                                });
                                validate_extension(
                                    f.file_name.as_deref(),
                                    &options.allowed_extensions,
                                )?;
                                validate_size(byte_size, &options)?;
                                Ok(OpenFileResult {
                                    data_base64,
                                    byte_size,
                                    file_name: f.file_name,
                                })
                            })
                            .collect::<Result<Vec<_>, _>>()
                    })
                    .transpose()
            })
    }
}

#[cfg(desktop)]
pub struct FileAccess<R: Runtime>(PhantomData<fn() -> R>);

#[cfg(desktop)]
impl<R: Runtime> FileAccess<R> {
    pub async fn save_file(
        &self,
        file_name: &str,
        data_base64: &str,
        options: SaveFileOptions,
    ) -> Result<(), FileAccessError> {
        let bytes = decode_base64(data_base64)?;
        validate_extension(Some(file_name), &options.allowed_extensions)?;

        let extensions = normalized_extensions(&options.allowed_extensions);
        let mut dialog = rfd::AsyncFileDialog::new().set_file_name(file_name);
        if !extensions.is_empty() {
            let filter_extensions: Vec<&str> = extensions.iter().map(String::as_str).collect();
            dialog = dialog.add_filter(
                options.filter_name.as_deref().unwrap_or("Allowed files"),
                &filter_extensions,
            );
        }

        let file = dialog.save_file().await;
        if let Some(file) = file {
            tokio::fs::write(file.path(), bytes)
                .await
                .map_err(|e| FileAccessError::new(WRITE_FAILED_ERROR, e.to_string()))?;
        }

        Ok(())
    }

    pub async fn open_file(
        &self,
        options: OpenFileOptions,
    ) -> Result<Option<OpenFileResult>, FileAccessError> {
        let extensions = normalized_extensions(&options.allowed_extensions);
        let mut dialog = rfd::AsyncFileDialog::new();
        if !extensions.is_empty() {
            let filter_extensions: Vec<&str> = extensions.iter().map(String::as_str).collect();
            dialog = dialog.add_filter(
                options.filter_name.as_deref().unwrap_or("Allowed files"),
                &filter_extensions,
            );
        }

        let file = dialog.pick_file().await;
        let Some(file) = file else {
            return Ok(None);
        };

        Self::read_file(file.path(), &options).await.map(Some)
    }

    pub async fn open_files(
        &self,
        options: OpenFileOptions,
    ) -> Result<Option<Vec<OpenFileResult>>, FileAccessError> {
        let extensions = normalized_extensions(&options.allowed_extensions);
        let mut dialog = rfd::AsyncFileDialog::new();
        if !extensions.is_empty() {
            let filter_extensions: Vec<&str> = extensions.iter().map(String::as_str).collect();
            dialog = dialog.add_filter(
                options.filter_name.as_deref().unwrap_or("Allowed files"),
                &filter_extensions,
            );
        }

        let files = dialog.pick_files().await;
        let Some(files) = files else {
            return Ok(None);
        };

        let mut results = Vec::with_capacity(files.len());
        for file in files {
            results.push(Self::read_file(file.path(), &options).await?);
        }

        Ok(Some(results))
    }

    async fn read_file(
        path: &std::path::Path,
        options: &OpenFileOptions,
    ) -> Result<OpenFileResult, FileAccessError> {
        use tokio::io::AsyncReadExt;

        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .map(str::to_string);
        validate_extension(file_name.as_deref(), &options.allowed_extensions)?;

        let f = tokio::fs::File::open(path)
            .await
            .map_err(|e| FileAccessError::new(READ_FAILED_ERROR, e.to_string()))?;

        let read_limit = options
            .max_bytes
            .map(|m| m.saturating_add(1))
            .unwrap_or(usize::MAX) as u64;
        let mut bytes = Vec::with_capacity(options.max_bytes.unwrap_or(8192));
        f.take(read_limit)
            .read_to_end(&mut bytes)
            .await
            .map_err(|e| FileAccessError::new(READ_FAILED_ERROR, e.to_string()))?;

        let byte_size = bytes.len();
        validate_size(byte_size, options)?;

        Ok(OpenFileResult {
            data_base64: STANDARD.encode(bytes),
            byte_size,
            file_name,
        })
    }
}

pub trait FileAccessExt<R: Runtime> {
    fn file_access(&self) -> &FileAccess<R>;
}

impl<R: Runtime, T: Manager<R>> FileAccessExt<R> for T {
    fn file_access(&self) -> &FileAccess<R> {
        self.state::<FileAccess<R>>().inner()
    }
}

#[tauri::command]
async fn save_file<R: Runtime>(
    app: tauri::AppHandle<R>,
    file_name: String,
    data_base64: String,
    mime_type: Option<String>,
    title: Option<String>,
    allowed_extensions: Option<Vec<String>>,
    filter_name: Option<String>,
) -> Result<(), FileAccessError> {
    let safe_file_name = validate_file_name(&file_name)?;
    app.file_access()
        .save_file(
            safe_file_name,
            &data_base64,
            SaveFileOptions {
                mime_type,
                title,
                allowed_extensions: allowed_extensions.unwrap_or_default(),
                filter_name,
            },
        )
        .await
}

#[tauri::command]
async fn open_file<R: Runtime>(
    app: tauri::AppHandle<R>,
    min_bytes: Option<usize>,
    max_bytes: Option<usize>,
    allowed_extensions: Option<Vec<String>>,
    mime_type: Option<String>,
    filter_name: Option<String>,
) -> Result<Option<OpenFileResult>, FileAccessError> {
    app.file_access()
        .open_file(OpenFileOptions {
            min_bytes,
            max_bytes,
            allowed_extensions: allowed_extensions.unwrap_or_default(),
            mime_type,
            filter_name,
        })
        .await
}

#[tauri::command]
async fn open_files<R: Runtime>(
    app: tauri::AppHandle<R>,
    min_bytes: Option<usize>,
    max_bytes: Option<usize>,
    allowed_extensions: Option<Vec<String>>,
    mime_type: Option<String>,
    filter_name: Option<String>,
) -> Result<Option<Vec<OpenFileResult>>, FileAccessError> {
    app.file_access()
        .open_files(OpenFileOptions {
            min_bytes,
            max_bytes,
            allowed_extensions: allowed_extensions.unwrap_or_default(),
            mime_type,
            filter_name,
        })
        .await
}

#[cfg(mobile)]
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("file-access")
        .invoke_handler(tauri::generate_handler![save_file, open_file, open_files])
        .setup(|app, api| {
            #[cfg(target_os = "android")]
            {
                let handle = api.register_android_plugin("app.tauri.fileaccess", "FileAccessPlugin")?;
                app.manage(FileAccess(handle));
            }
            #[cfg(target_os = "ios")]
            {
                let handle = api.register_ios_plugin(init_plugin_file_access)?;
                app.manage(FileAccess(handle));
            }
            Ok(())
        })
        .build()
}

#[cfg(not(mobile))]
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("file-access")
        .invoke_handler(tauri::generate_handler![save_file, open_file, open_files])
        .setup(|app, _api| {
            #[cfg(desktop)]
            {
                app.manage(FileAccess::<R>(PhantomData));
            }
            Ok(())
        })
        .build()
}
