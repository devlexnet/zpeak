// Transcribes WAV files with Apple's on-device speech recognition and prints one JSON line per file:
// {"id", "system", "hypothesis", "decode_ms", "audio_s"}.
//
//   apple-speech <transcriber|recognizer> <locale> <wav>...
//
// "transcriber" is macOS 26's SpeechAnalyzer with SpeechTranscriber; "recognizer" is
// SFSpeechRecognizer with requiresOnDeviceRecognition. Neither is proven to be the Dictation
// feature's own pipeline, so results are labelled "Apple Speech".
import AVFoundation
import Foundation
import Speech

func emit(_ id: String, _ system: String, _ text: String, _ ms: Double, _ seconds: Double) {
    let line: [String: Any] = ["id": id, "system": system, "hypothesis": text, "decode_ms": ms, "audio_s": seconds]
    let data = try! JSONSerialization.data(withJSONObject: line, options: [.sortedKeys])
    print(String(data: data, encoding: .utf8)!)
    fflush(stdout)
}

func fail(_ message: String) -> Never {
    FileHandle.standardError.write((message + "\n").data(using: .utf8)!)
    exit(1)
}

let args = CommandLine.arguments
guard args.count >= 4 else { fail("Usage: apple-speech <transcriber|recognizer> <locale> <wav>...") }
let (mode, locale, files) = (args[1], Locale(identifier: args[2]), Array(args[3...]))
let id = { (path: String) in URL(fileURLWithPath: path).deletingPathExtension().lastPathComponent }

func duration(_ url: URL) throws -> Double {
    let file = try AVAudioFile(forReading: url)
    return Double(file.length) / file.processingFormat.sampleRate
}

@available(macOS 26.0, *)
func transcriber() async throws {
    let module = SpeechTranscriber(locale: locale, preset: .transcription)
    guard await SpeechTranscriber.supportedLocales.contains(where: { $0.identifier(.bcp47) == locale.identifier(.bcp47) }) else {
        fail("SpeechTranscriber doesn't support \(locale.identifier)")
    }
    if let request = try await AssetInventory.assetInstallationRequest(supporting: [module]) {
        FileHandle.standardError.write("Downloading Apple's speech model for \(locale.identifier)…\n".data(using: .utf8)!)
        try await request.downloadAndInstall()
    }
    for path in files {
        let url = URL(fileURLWithPath: path)
        let seconds = try duration(url)
        let file = try AVAudioFile(forReading: url)
        let started = Date()
        let module = SpeechTranscriber(locale: locale, preset: .transcription)
        let analyzer = SpeechAnalyzer(modules: [module])
        async let text: String = module.results.reduce(into: "") { all, result in
            if result.isFinal { all += String(result.text.characters) }
        }
        if let last = try await analyzer.analyzeSequence(from: file) {
            try await analyzer.finalizeAndFinish(through: last)
        } else {
            await analyzer.cancelAndFinishNow()
        }
        let heard = try await text
        emit(id(path), "Apple Speech (SpeechTranscriber)", heard.trimmingCharacters(in: .whitespacesAndNewlines),
             Date().timeIntervalSince(started) * 1000, seconds)
    }
}

func recognizer() async throws {
    let status = await withCheckedContinuation { done in SFSpeechRecognizer.requestAuthorization { done.resume(returning: $0) } }
    guard status == .authorized else { fail("Speech recognition isn't allowed (status \(status.rawValue)): allow it in System Settings → Privacy & Security → Speech Recognition") }
    guard let recognizer = SFSpeechRecognizer(locale: locale), recognizer.supportsOnDeviceRecognition else {
        fail("No on-device SFSpeechRecognizer for \(locale.identifier)")
    }
    for path in files {
        let url = URL(fileURLWithPath: path)
        let seconds = try duration(url)
        let request = SFSpeechURLRecognitionRequest(url: url)
        request.requiresOnDeviceRecognition = true
        request.addsPunctuation = true
        let started = Date()
        let heard: String = try await withCheckedThrowingContinuation { done in
            var finished = false
            // On longer clips the final result is sometimes empty after full partial ones (macOS
            // 26.6): the last partial stands in for it then.
            var last = ""
            recognizer.recognitionTask(with: request) { result, error in
                if finished { return }
                if let result {
                    let text = result.bestTranscription.formattedString
                    if !text.isEmpty { last = text }
                    if result.isFinal { finished = true; done.resume(returning: text.isEmpty ? last : text) }
                } else if let error {
                    finished = true
                    // "No speech detected" is an answer, not a failure.
                    if (error as NSError).code == 1110 { done.resume(returning: last) } else { done.resume(throwing: error) }
                }
            }
        }
        emit(id(path), "Apple Speech (SFSpeechRecognizer)", heard, Date().timeIntervalSince(started) * 1000, seconds)
    }
}

Task {
    do {
        switch mode {
        case "transcriber":
            guard #available(macOS 26.0, *) else { fail("SpeechTranscriber needs macOS 26") }
            try await transcriber()
        case "recognizer": try await recognizer()
        default: fail("Unknown mode \(mode)")
        }
        exit(0)
    } catch {
        fail("Apple Speech failed: \(error)")
    }
}
RunLoop.main.run()
