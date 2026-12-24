package com.foobar.plus

object ApeNative {
    init { try { System.loadLibrary("apejni") } catch (_: Throwable) {} }
    @JvmStatic external fun nativeOpen(path: String): Long
    @JvmStatic external fun nativeInfo(h: Long): IntArray?
    @JvmStatic external fun nativeRead(h: Long, out: ByteArray, maxBlocks: Int): Int
    @JvmStatic external fun nativeSeek(h: Long, block: Long): Int
    @JvmStatic external fun nativeClose(h: Long)
    @JvmStatic external fun nativeCompress(wav: String, ape: String, level: Int, threads: Int): Int
    @JvmStatic external fun nativeDecompress(ape: String, wav: String, threads: Int): Int
    @JvmStatic external fun nativeVerify(ape: String, quick: Int, threads: Int): Int
    fun open(p: String) = nativeOpen(p)
    fun info(h: Long) = nativeInfo(h) ?: IntArray(9)
    fun read(h: Long, b: ByteArray, n: Int) = nativeRead(h, b, n)
    fun seek(h: Long, block: Long) = nativeSeek(h, block)
    fun close(h: Long) = nativeClose(h)
    private fun threads() = Runtime.getRuntime().availableProcessors().coerceIn(1, 8)
    fun compress(wav: String, ape: String, level: Int): Int = nativeCompress(wav, ape, level, threads())
    fun decompress(ape: String, wav: String): Int = nativeDecompress(ape, wav, threads())
    fun verify(ape: String, full: Boolean): Int = nativeVerify(ape, if (full) 0 else 1, threads())
}
