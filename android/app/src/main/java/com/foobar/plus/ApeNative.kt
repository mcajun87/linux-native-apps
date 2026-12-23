package com.foobar.plus

object ApeNative {
    init { try { System.loadLibrary("apejni") } catch (_: Throwable) {} }
    @JvmStatic external fun nativeOpen(path: String): Long
    @JvmStatic external fun nativeInfo(h: Long): IntArray?
    @JvmStatic external fun nativeRead(h: Long, out: ByteArray, maxBlocks: Int): Int
    @JvmStatic external fun nativeSeek(h: Long, block: Long): Int
    @JvmStatic external fun nativeClose(h: Long)
    fun open(p: String) = nativeOpen(p)
    fun info(h: Long) = nativeInfo(h) ?: IntArray(9)
    fun read(h: Long, b: ByteArray, n: Int) = nativeRead(h, b, n)
    fun seek(h: Long, block: Long) = nativeSeek(h, block)
    fun close(h: Long) = nativeClose(h)
}
