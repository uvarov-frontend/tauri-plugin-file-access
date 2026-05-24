import Foundation
import Tauri
import UIKit
import UniformTypeIdentifiers

private struct SaveFileArgs: Decodable {
  let fileName: String
  let dataBase64: String
  let mimeType: String?
  let allowedExtensions: [String]?
}

private struct OpenFileArgs: Decodable {
  let minBytes: Int?
  let maxBytes: Int?
  let allowedExtensions: [String]?
  let mimeType: String?
}

private enum FileAccessError: LocalizedError {
  case fileTooLarge
  case fileTooSmall
  case invalidExtension
  case invalidFileName
  case invalidBase64
  case operationInProgress
  case noViewController
  case readFailed
  case writeFailed

  var errorDescription: String? {
    switch self {
    case .fileTooLarge:
      return "FILE_TOO_LARGE"
    case .fileTooSmall:
      return "FILE_TOO_SMALL"
    case .invalidExtension:
      return "INVALID_EXTENSION"
    case .invalidFileName:
      return "INVALID_FILE_NAME"
    case .invalidBase64:
      return "INVALID_BASE64"
    case .operationInProgress:
      return "OPERATION_IN_PROGRESS"
    case .noViewController:
      return "NO_VIEW_CONTROLLER"
    case .readFailed:
      return "READ_FAILED"
    case .writeFailed:
      return "WRITE_FAILED"
    }
  }
}

class FileAccessPlugin: Plugin {
  private var pendingOpenInvoke: Invoke?
  private var pendingOpenOptions = OpenFileArgs(
    minBytes: nil,
    maxBytes: nil,
    allowedExtensions: nil,
    mimeType: nil
  )
  private var isMultipleSelection = false
  private var tempFileURL: URL?
  private var isPresenting = false

  @objc public func saveFile(_ invoke: Invoke) {
    DispatchQueue.main.async {
      guard self.beginOperation(invoke) else { return }

      do {
        let args = try invoke.parseArgs(SaveFileArgs.self)
        let safeFileName = try self.validateFileName(args.fileName)
        try self.validateExtension(safeFileName, args.allowedExtensions)

        guard let data = Data(base64Encoded: args.dataBase64) else {
          self.finishOperation()
          invoke.reject(FileAccessError.invalidBase64.localizedDescription)
          return
        }

        guard let viewController = self.manager.viewController else {
          self.finishOperation()
          invoke.reject(FileAccessError.noViewController.localizedDescription)
          return
        }

        let tempURL = FileManager.default.temporaryDirectory
          .appendingPathComponent(safeFileName, isDirectory: false)
        do {
          try data.write(to: tempURL, options: .atomic)
        } catch {
          self.finishOperation()
          invoke.reject(FileAccessError.writeFailed.localizedDescription)
          return
        }

        self.tempFileURL = tempURL

        let activityVC = UIActivityViewController(activityItems: [tempURL], applicationActivities: nil)

        if let popover = activityVC.popoverPresentationController {
          popover.sourceView = viewController.view
          popover.sourceRect = CGRect(
            x: viewController.view.bounds.midX,
            y: viewController.view.bounds.midY,
            width: 0, height: 0
          )
          popover.permittedArrowDirections = []
        }

        activityVC.completionWithItemsHandler = { [weak self] _, _, _, error in
          self?.cleanupTemp()
          self?.finishOperation()
          if error != nil {
            invoke.reject(FileAccessError.writeFailed.localizedDescription)
          } else {
            invoke.resolve()
          }
        }

        viewController.present(activityVC, animated: true)
      } catch {
        self.cleanupTemp()
        self.finishOperation()
        invoke.reject(error.localizedDescription)
      }
    }
  }

  @objc public func openFile(_ invoke: Invoke) {
    DispatchQueue.main.async {
      guard self.beginOperation(invoke) else { return }

      do {
        let args = try invoke.parseArgs(OpenFileArgs.self)

        guard let viewController = self.manager.viewController else {
          self.finishOperation()
          invoke.reject(FileAccessError.noViewController.localizedDescription)
          return
        }

        self.pendingOpenInvoke = invoke
        self.pendingOpenOptions = args
        self.isMultipleSelection = false

        let picker = UIDocumentPickerViewController(
          forOpeningContentTypes: self.contentTypes(for: args),
          asCopy: true
        )
        picker.allowsMultipleSelection = false
        picker.delegate = self

        viewController.present(picker, animated: true)
      } catch {
        self.finishOperation()
        invoke.reject(error.localizedDescription)
      }
    }
  }

  @objc public func openFiles(_ invoke: Invoke) {
    DispatchQueue.main.async {
      guard self.beginOperation(invoke) else { return }

      do {
        let args = try invoke.parseArgs(OpenFileArgs.self)

        guard let viewController = self.manager.viewController else {
          self.finishOperation()
          invoke.reject(FileAccessError.noViewController.localizedDescription)
          return
        }

        self.pendingOpenInvoke = invoke
        self.pendingOpenOptions = args
        self.isMultipleSelection = true

        let picker = UIDocumentPickerViewController(
          forOpeningContentTypes: self.contentTypes(for: args),
          asCopy: true
        )
        picker.allowsMultipleSelection = true
        picker.delegate = self

        viewController.present(picker, animated: true)
      } catch {
        self.finishOperation()
        invoke.reject(error.localizedDescription)
      }
    }
  }

  private func cleanupTemp() {
    if let url = tempFileURL {
      try? FileManager.default.removeItem(at: url)
      tempFileURL = nil
    }
  }

  private func beginOperation(_ invoke: Invoke) -> Bool {
    guard !isPresenting && pendingOpenInvoke == nil else {
      invoke.reject(FileAccessError.operationInProgress.localizedDescription)
      return false
    }

    isPresenting = true
    return true
  }

  private func finishOperation() {
    isPresenting = false
    isMultipleSelection = false
    pendingOpenInvoke = nil
    pendingOpenOptions = OpenFileArgs(
      minBytes: nil,
      maxBytes: nil,
      allowedExtensions: nil,
      mimeType: nil
    )
  }

  private func validateFileName(_ fileName: String) throws -> String {
    let hasControlCharacter = fileName.unicodeScalars.contains {
      CharacterSet.controlCharacters.contains($0)
    }
    let isValid = !fileName.isEmpty &&
      !fileName.contains("/") &&
      !fileName.contains("\\") &&
      !fileName.contains("..") &&
      !hasControlCharacter

    guard isValid else {
      throw FileAccessError.invalidFileName
    }

    return fileName
  }

  private func normalizedExtensions(_ allowedExtensions: [String]?) -> [String] {
    return (allowedExtensions ?? [])
      .map { $0.trimmingCharacters(in: .whitespacesAndNewlines).trimmingCharacters(in: CharacterSet(charactersIn: ".")).lowercased() }
      .filter { !$0.isEmpty }
  }

  private func validateExtension(_ fileName: String, _ allowedExtensions: [String]?) throws {
    let normalized = normalizedExtensions(allowedExtensions)
    guard !normalized.isEmpty else { return }

    let ext = URL(fileURLWithPath: fileName).pathExtension.lowercased()
    guard !ext.isEmpty, normalized.contains(ext) else {
      throw FileAccessError.invalidExtension
    }
  }

  private func validateSize(_ byteSize: Int, _ options: OpenFileArgs) throws {
    if let maxBytes = options.maxBytes, byteSize > maxBytes {
      throw FileAccessError.fileTooLarge
    }

    if let minBytes = options.minBytes, byteSize < minBytes {
      throw FileAccessError.fileTooSmall
    }
  }

  private func readDataWithLimit(from url: URL, options: OpenFileArgs) throws -> Data {
    if let maxBytes = options.maxBytes,
       let size = try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize,
       size > maxBytes {
      throw FileAccessError.fileTooLarge
    }

    let handle = try FileHandle(forReadingFrom: url)
    defer {
      try? handle.close()
    }

    var data = Data()
    while true {
      let remainingBytes = options.maxBytes.map { max(1, $0 + 1 - data.count) } ?? 8192
      let readCount = min(8192, remainingBytes)
      let chunk = try handle.read(upToCount: readCount) ?? Data()
      if chunk.isEmpty {
        break
      }
      data.append(chunk)
      try validateSize(data.count, options)
    }

    return data
  }

  private func contentTypes(for options: OpenFileArgs) -> [UTType] {
    let fromExtensions = normalizedExtensions(options.allowedExtensions)
      .compactMap { UTType(filenameExtension: $0) }

    if !fromExtensions.isEmpty {
      return fromExtensions
    }

    if let mimeType = options.mimeType, let type = UTType(mimeType: mimeType) {
      return [type]
    }

    return [.data]
  }
}

extension FileAccessPlugin: UIDocumentPickerDelegate {
  func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
    guard let invoke = pendingOpenInvoke else { return }
    let options = pendingOpenOptions
    let multiple = isMultipleSelection
    finishOperation()

    if multiple {
      var fileResults: [[String: Any]] = []
      for url in urls {
        do {
          let fileName = url.lastPathComponent
          try validateExtension(fileName, options.allowedExtensions)
          let data = try readDataWithLimit(from: url, options: options)
          try validateSize(data.count, options)
          fileResults.append([
            "dataBase64": data.base64EncodedString(),
            "byteSize": data.count,
            "fileName": fileName,
          ])
        } catch {
          invoke.reject(error.localizedDescription)
          return
        }
      }
      invoke.resolve(["files": fileResults])
    } else {
      guard let url = urls.first else {
        invoke.resolve(["dataBase64": NSNull()])
        return
      }

      do {
        let fileName = url.lastPathComponent
        try validateExtension(fileName, options.allowedExtensions)
        let data = try readDataWithLimit(from: url, options: options)
        try validateSize(data.count, options)

        invoke.resolve([
          "dataBase64": data.base64EncodedString(),
          "byteSize": data.count,
          "fileName": fileName,
        ])
      } catch {
        invoke.reject(error.localizedDescription)
      }
    }
  }

  func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
    let invoke = pendingOpenInvoke
    let multiple = isMultipleSelection
    cleanupTemp()
    finishOperation()
    if multiple {
      invoke?.resolve(["files": NSNull()])
    } else {
      invoke?.resolve(["dataBase64": NSNull()])
    }
  }
}

extension FileAccessPlugin: @unchecked Sendable {}

@_cdecl("init_plugin_file_access")
func initPlugin() -> Plugin {
  FileAccessPlugin()
}
