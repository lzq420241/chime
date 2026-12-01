// CPU beam search needs a bounded multi-second polling horizon, without busy waiting.
enum IntelAsyncTiming {
    static let pollDelaysMs = [20, 30, 50]
        + Array(repeating: 100, count: 19)
        + Array(repeating: 250, count: 32)
}
