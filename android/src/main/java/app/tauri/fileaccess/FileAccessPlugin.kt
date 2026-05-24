package app.tauri.fileaccess

import android.app.Activity
import android.content.Intent
import android.database.Cursor
import android.net.Uri
import android.provider.OpenableColumns
import android.util.Base64
import androidx.activity.result.ActivityResult
import androidx.core.content.FileProvider
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.ByteArrayOutputStream
import java.io.File

@InvokeArg
class SaveFileArgs {
    lateinit var fileName: String
    lateinit var dataBase64: String
    var mimeType: String? = null
    var title: String? = null
    var allowedExtensions: Array<String> = emptyArray()
}

@InvokeArg
class OpenFileArgs {
    var minBytes: Long? = null
    var maxBytes: Long? = null
    var allowedExtensions: Array<String> = emptyArray()
    var mimeType: String? = null
    var filterName: String? = null
}

@TauriPlugin
class FileAccessPlugin(private val activity: Activity) : Plugin(activity) {
    private var pendingOpenOptions: OpenFileArgs? = null

    @Command
    fun saveFile(invoke: Invoke) {
        try {
            val args = invoke.parseArgs(SaveFileArgs::class.java)
            val safeFileName = validateFileName(args.fileName)
            validateExtension(safeFileName, args.allowedExtensions)
            val bytes = try {
                Base64.decode(args.dataBase64, Base64.DEFAULT)
            } catch (_: IllegalArgumentException) {
                throw IllegalArgumentException("INVALID_BASE64")
            }

            val exportDir = File(activity.cacheDir, "file-access-exports")
            if (exportDir.exists()) {
                exportDir.listFiles()?.forEach { it.delete() }
            }
            if (!exportDir.exists() && !exportDir.mkdirs()) {
                throw IllegalStateException("WRITE_FAILED")
            }

            val file = File(exportDir, safeFileName)
            file.writeBytes(bytes)

            val uri = FileProvider.getUriForFile(
                activity,
                "${activity.packageName}.fileaccess.fileprovider",
                file,
            )

            val mimeType = args.mimeType ?: "*/*"
            val title = args.title ?: safeFileName
            val intent = Intent(Intent.ACTION_SEND).apply {
                type = mimeType
                putExtra(Intent.EXTRA_STREAM, uri)
                putExtra(Intent.EXTRA_SUBJECT, title)
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            }

            activity.startActivity(Intent.createChooser(intent, title))
            invoke.resolve()
        } catch (e: IllegalArgumentException) {
            invoke.reject(e.message ?: "INVALID_FILE_NAME")
        } catch (e: Exception) {
            invoke.reject(e.message ?: "WRITE_FAILED")
        }
    }

    @Command
    fun openFile(invoke: Invoke) {
        try {
            if (pendingOpenOptions != null) {
                invoke.reject("OPERATION_IN_PROGRESS")
                return
            }

            val args = invoke.parseArgs(OpenFileArgs::class.java)
            pendingOpenOptions = args

            val intent = Intent(Intent.ACTION_GET_CONTENT).apply {
                type = args.mimeType ?: "*/*"
                addCategory(Intent.CATEGORY_OPENABLE)
            }
            startActivityForResult(invoke, Intent.createChooser(intent, args.filterName), "onFileOpened")
        } catch (e: Exception) {
            pendingOpenOptions = null
            invoke.reject(e.message ?: "PICKER_FAILED")
        }
    }

    @Command
    fun openFiles(invoke: Invoke) {
        try {
            if (pendingOpenOptions != null) {
                invoke.reject("OPERATION_IN_PROGRESS")
                return
            }

            val args = invoke.parseArgs(OpenFileArgs::class.java)
            pendingOpenOptions = args

            val intent = Intent(Intent.ACTION_GET_CONTENT).apply {
                type = args.mimeType ?: "*/*"
                addCategory(Intent.CATEGORY_OPENABLE)
                putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
            }
            startActivityForResult(invoke, Intent.createChooser(intent, args.filterName), "onFilesOpened")
        } catch (e: Exception) {
            pendingOpenOptions = null
            invoke.reject(e.message ?: "PICKER_FAILED")
        }
    }

    @ActivityCallback
    private fun onFileOpened(invoke: Invoke, result: ActivityResult) {
        val options = pendingOpenOptions ?: OpenFileArgs()
        pendingOpenOptions = null

        if (result.resultCode != Activity.RESULT_OK) {
            invoke.resolve(JSObject().apply { put("dataBase64", null) })
            return
        }

        val uri = result.data?.data ?: run {
            invoke.resolve(JSObject().apply { put("dataBase64", null) })
            return
        }

        try {
            val fileName = getDisplayName(uri)
            validateExtension(fileName, options.allowedExtensions)
            val bytes = readBytesWithLimit(uri, options.maxBytes)
            validateSize(bytes.size.toLong(), options)

            invoke.resolve(JSObject().apply {
                put("dataBase64", Base64.encodeToString(bytes, Base64.NO_WRAP))
                put("byteSize", bytes.size)
                put("fileName", fileName)
            })
        } catch (e: IllegalArgumentException) {
            invoke.reject(e.message ?: "READ_FAILED")
        } catch (e: Exception) {
            invoke.reject(e.message ?: "READ_FAILED")
        }
    }

    @ActivityCallback
    private fun onFilesOpened(invoke: Invoke, result: ActivityResult) {
        val options = pendingOpenOptions ?: OpenFileArgs()
        pendingOpenOptions = null

        if (result.resultCode != Activity.RESULT_OK) {
            invoke.resolve(JSObject().apply { put("files", null) })
            return
        }

        val uris = mutableListOf<Uri>()
        val clipData = result.data?.clipData
        if (clipData != null) {
            for (i in 0 until clipData.itemCount) {
                uris.add(clipData.getItemAt(i).uri)
            }
        } else {
            result.data?.data?.let { uris.add(it) }
        }

        if (uris.isEmpty()) {
            invoke.resolve(JSObject().apply { put("files", null) })
            return
        }

        try {
            val filesArray = JSArray()
            for (uri in uris) {
                val fileName = getDisplayName(uri)
                validateExtension(fileName, options.allowedExtensions)
                val bytes = readBytesWithLimit(uri, options.maxBytes)
                validateSize(bytes.size.toLong(), options)

                filesArray.put(JSObject().apply {
                    put("dataBase64", Base64.encodeToString(bytes, Base64.NO_WRAP))
                    put("byteSize", bytes.size)
                    put("fileName", fileName)
                })
            }
            invoke.resolve(JSObject().apply { put("files", filesArray) })
        } catch (e: IllegalArgumentException) {
            invoke.reject(e.message ?: "READ_FAILED")
        } catch (e: Exception) {
            invoke.reject(e.message ?: "READ_FAILED")
        }
    }

    private fun readBytesWithLimit(uri: Uri, maxBytes: Long?): ByteArray {
        val input = activity.contentResolver.openInputStream(uri)
            ?: throw IllegalStateException("READ_FAILED")
        val output = ByteArrayOutputStream()
        val buffer = ByteArray(DEFAULT_BUFFER_SIZE)
        var total = 0L

        input.use {
            while (true) {
                val read = it.read(buffer)
                if (read == -1) break
                total += read.toLong()
                if (maxBytes != null && total > maxBytes) {
                    throw IllegalArgumentException("FILE_TOO_LARGE")
                }
                output.write(buffer, 0, read)
            }
        }

        return output.toByteArray()
    }

    private fun getDisplayName(uri: Uri): String? {
        var cursor: Cursor? = null
        return try {
            cursor = activity.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
            if (cursor != null && cursor.moveToFirst()) {
                val index = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                if (index >= 0) cursor.getString(index) else null
            } else {
                null
            }
        } finally {
            cursor?.close()
        }
    }

    private fun validateFileName(fileName: String): String {
        val isValid = fileName.isNotBlank() &&
            !fileName.contains("/") &&
            !fileName.contains("\\") &&
            !fileName.contains("..") &&
            fileName.none { Character.isISOControl(it) }

        if (!isValid) {
            throw IllegalArgumentException("INVALID_FILE_NAME")
        }

        return fileName
    }

    private fun normalizeExtensions(allowedExtensions: Array<String>): List<String> {
        return allowedExtensions
            .map { it.trim().removePrefix(".").lowercase() }
            .filter { it.isNotEmpty() }
    }

    private fun validateExtension(fileName: String?, allowedExtensions: Array<String>) {
        val normalized = normalizeExtensions(allowedExtensions)
        if (normalized.isEmpty()) return

        val extension = fileName?.substringAfterLast('.', missingDelimiterValue = "")?.lowercase()
        if (extension.isNullOrEmpty() || !normalized.contains(extension)) {
            throw IllegalArgumentException("INVALID_EXTENSION")
        }
    }

    private fun validateSize(byteSize: Long, options: OpenFileArgs) {
        val maxBytes = options.maxBytes
        if (maxBytes != null && byteSize > maxBytes) {
            throw IllegalArgumentException("FILE_TOO_LARGE")
        }

        val minBytes = options.minBytes
        if (minBytes != null && byteSize < minBytes) {
            throw IllegalArgumentException("FILE_TOO_SMALL")
        }
    }
}
