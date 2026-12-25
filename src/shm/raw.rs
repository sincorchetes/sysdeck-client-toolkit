// SPDX-License-Identifier: MIT AND GPL-3.0-or-later
// Copyright (c) 2018 Victor Berger and the Smithay contributors (MIT)
// Copyright (C) 2026 Álvaro Castillo, for the changes made since the fork (GPL-3.0-or-later)

//! A raw shared memory pool handler.
//!
//! This is intended as a safe building block for higher level shared memory pool abstractions and is not
//! encouraged for most library users.

use rustix::{
    io::Errno,
    shm::{Mode, ShmOFlags},
};
use std::{
    fs::File,
    io,
    os::unix::prelude::{AsFd, OwnedFd},
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use memmap2::MmapMut;
use wayland_client::{
    backend::ObjectData,
    protocol::{wl_buffer, wl_shm, wl_shm_pool},
    Dispatch, Proxy, QueueHandle, WEnum,
};

use crate::globals::ProvidesBoundGlobal;

use super::CreatePoolError;

/// A raw handler for file backed shared memory pools.
///
/// This type of pool will create the SHM memory pool and provide a way to resize the pool.
///
/// This pool does not release buffers. If you need this, use one of the higher level pools.
#[derive(Debug)]
pub struct RawPool {
    pool: wl_shm_pool::WlShmPool,
    len: usize,
    mem_file: File,
    mmap: MmapMut,
}

impl RawPool {
    pub fn new(
        len: usize,
        shm: &impl ProvidesBoundGlobal<wl_shm::WlShm, 1>,
    ) -> Result<RawPool, CreatePoolError> {
        let pool_size = pool_size(len)?;
        let shm = shm.bound_global()?;
        let shm_fd = RawPool::create_shm_fd()?;
        let mem_file = File::from(shm_fd);
        mem_file.set_len(len as u64)?;

        let pool = shm
            .send_constructor(
                wl_shm::Request::CreatePool { fd: mem_file.as_fd(), size: pool_size },
                Arc::new(ShmPoolData),
            )
            .unwrap_or_else(|_| Proxy::inert(shm.backend().clone()));
        let mmap = map_pool(&mem_file)?;

        Ok(RawPool { pool, len, mem_file, mmap })
    }

    /// Resizes the memory pool, notifying the server the pool has changed in size.
    ///
    /// The wl_shm protocol only allows the pool to be made bigger. If the new size is smaller than the
    /// current size of the pool, this function will do nothing.
    ///
    /// A size that `wl_shm` cannot take (zero, or more than `i32::MAX` bytes) is an error. If the file
    /// cannot be grown or mapped, the pool is left as it was.
    pub fn resize(&mut self, size: usize) -> io::Result<()> {
        if size > self.len {
            let pool_size = pool_size(size)?;
            self.mem_file.set_len(size as u64)?;
            let mmap = map_pool(&self.mem_file)?;
            self.pool.resize(pool_size);
            self.len = size;
            self.mmap = mmap;
        }

        Ok(())
    }

    /// Returns a reference to the underlying shared memory file using the memmap2 crate.
    pub fn mmap(&mut self) -> &mut MmapMut {
        &mut self.mmap
    }

    /// Returns the size of the mempool
    #[allow(clippy::len_without_is_empty)]
    pub fn len(&self) -> usize {
        self.len
    }

    /// Create a new buffer to this pool.
    ///
    /// ## Parameters
    /// - `offset`: the offset (in bytes) from the beginning of the pool at which this buffer starts.
    /// - `width` and `height`: the width and height of the buffer in pixels.
    /// - `stride`: distance (in bytes) between the beginning of a row and the next one.
    /// - `format`: the encoding format of the pixels.
    ///
    /// The encoding format of the pixels must be supported by the compositor or else a protocol error is
    /// risen. You can ensure the format is supported by listening to [`Shm::formats`](crate::shm::Shm::formats).
    ///
    /// Note this function only creates the wl_buffer object, you will need to write to the pixels using the
    /// [`io::Write`] implementation or [`RawPool::mmap`].
    #[allow(clippy::too_many_arguments)]
    pub fn create_buffer<D, U>(
        &mut self,
        offset: i32,
        width: i32,
        height: i32,
        stride: i32,
        format: wl_shm::Format,
        udata: U,
        qh: &QueueHandle<D>,
    ) -> wl_buffer::WlBuffer
    where
        D: Dispatch<wl_buffer::WlBuffer, U> + 'static,
        U: Send + Sync + 'static,
    {
        self.pool.create_buffer(offset, width, height, stride, format, qh, udata)
    }

    /// Create a new buffer to this pool.
    ///
    /// This is identical to [Self::create_buffer], but allows using a custom [ObjectData]
    /// implementation instead of relying on the [Dispatch] interface.
    #[allow(clippy::too_many_arguments)]
    pub fn create_buffer_raw(
        &mut self,
        offset: i32,
        width: i32,
        height: i32,
        stride: i32,
        format: wl_shm::Format,
        data: Arc<dyn ObjectData + 'static>,
    ) -> wl_buffer::WlBuffer {
        self.pool
            .send_constructor(
                wl_shm_pool::Request::CreateBuffer {
                    offset,
                    width,
                    height,
                    stride,
                    format: WEnum::Value(format),
                },
                data,
            )
            .unwrap_or_else(|_| Proxy::inert(self.pool.backend().clone()))
    }

    /// Returns the pool object used to communicate with the server.
    pub fn pool(&self) -> &wl_shm_pool::WlShmPool {
        &self.pool
    }
}

impl io::Write for RawPool {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        io::Write::write(&mut self.mem_file, buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        io::Write::flush(&mut self.mem_file)
    }
}

impl io::Seek for RawPool {
    fn seek(&mut self, pos: io::SeekFrom) -> io::Result<u64> {
        io::Seek::seek(&mut self.mem_file, pos)
    }
}

impl RawPool {
    fn create_shm_fd() -> io::Result<OwnedFd> {
        #[cfg(target_os = "linux")]
        {
            match RawPool::create_memfd() {
                Ok(fd) => return Ok(fd),

                // Not supported, use fallback.
                Err(Errno::NOSYS) => (),

                Err(err) => return Err(Into::<io::Error>::into(err)),
            };
        }

        let mut mem_file_handle = shm_name();

        loop {
            let flags = ShmOFlags::CREATE | ShmOFlags::EXCL | ShmOFlags::RDWR;

            let mode = Mode::RUSR | Mode::WUSR;

            match rustix::shm::shm_open(mem_file_handle.as_str(), flags, mode) {
                Ok(fd) => match rustix::shm::shm_unlink(mem_file_handle.as_str()) {
                    Ok(_) => return Ok(fd),

                    Err(errno) => {
                        return Err(errno.into());
                    }
                },

                Err(Errno::EXIST) => {
                    // Change the handle if we happen to be duplicate.
                    mem_file_handle = shm_name();

                    continue;
                }

                Err(Errno::INTR) => continue,

                Err(err) => return Err(err.into()),
            }
        }
    }

    #[cfg(target_os = "linux")]
    fn create_memfd() -> rustix::io::Result<OwnedFd> {
        use rustix::fs::{MemfdFlags, SealFlags};

        loop {
            let name = c"sysdeck-client-toolkit";
            let flags = MemfdFlags::ALLOW_SEALING | MemfdFlags::CLOEXEC;

            match rustix::fs::memfd_create(name, flags) {
                Ok(fd) => {
                    // We only need to seal for the purposes of optimization, ignore the errors.
                    let _ = rustix::fs::fcntl_add_seals(&fd, SealFlags::SHRINK | SealFlags::SEAL);
                    return Ok(fd);
                }

                Err(Errno::INTR) => continue,

                Err(err) => return Err(err),
            }
        }
    }
}

/// The size of a pool as `wl_shm` takes it, an `i32` that must be positive.
///
/// Anything else is an error here: sent as it is, a size that does not fit (`as i32` would make it
/// negative) or is zero is a protocol error, and the compositor closes the connection.
fn pool_size(len: usize) -> io::Result<i32> {
    match i32::try_from(len) {
        Ok(size) if size > 0 => Ok(size),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the size of a shm pool must be between 1 and i32::MAX bytes",
        )),
    }
}

/// A name for `shm_open` that is likely to be free. A clock before 1970 only makes it less unique.
fn shm_name() -> String {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.subsec_nanos());
    format!("/sysdeck-client-toolkit-{nanos}")
}

/// Maps the whole of `file`, the memory of a pool.
fn map_pool(file: &File) -> io::Result<MmapMut> {
    // SAFETY, in three parts. The first two hold; the third does not, and it is a limit of `wl_shm`
    // that is listed under "Known work" in AGENTS.md.
    // - Validity: `file` is open for reading and writing, and the mapping is as long as the file is
    //   when it is made.
    // - Lifetime: the mapping outlives a close of `file`, and `RawPool` keeps `file` anyway. On Linux
    //   the file is sealed against shrinking (when the seals could be added), so the compositor
    //   cannot truncate it behind the mapping and cause a SIGBUS. The `shm_open` fallback has no seal.
    // - Aliasing: the compositor maps the same memory and may write to it at any time, which
    //   `MmapMut`, and the `&mut [u8]` that `RawPool::mmap` hands out, cannot express.
    unsafe { MmapMut::map_mut(file) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pool_size_that_fits_wl_shm_is_kept() {
        assert_eq!(pool_size(1).unwrap(), 1);
        assert_eq!(pool_size(4096).unwrap(), 4096);
        assert_eq!(pool_size(i32::MAX as usize).unwrap(), i32::MAX);
    }

    #[test]
    fn an_empty_pool_is_refused() {
        assert_eq!(pool_size(0).unwrap_err().kind(), io::ErrorKind::InvalidInput);
    }

    #[test]
    fn a_pool_bigger_than_an_i32_is_refused_instead_of_going_negative() {
        let too_big = i32::MAX as usize + 1;

        assert_eq!(pool_size(too_big).unwrap_err().kind(), io::ErrorKind::InvalidInput);
        assert_eq!(pool_size(usize::MAX).unwrap_err().kind(), io::ErrorKind::InvalidInput);
    }

    #[test]
    fn a_shm_name_is_a_path_under_the_root_of_shm() {
        let name = shm_name();

        assert!(name.starts_with("/sysdeck-client-toolkit-"));
        assert!(!name[1..].contains('/'));
    }

    #[test]
    fn a_pool_file_is_mapped_in_its_whole_length() {
        let fd = RawPool::create_shm_fd().unwrap();
        let file = File::from(fd);
        file.set_len(8192).unwrap();

        let mmap = map_pool(&file).unwrap();

        assert_eq!(mmap.len(), 8192);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_pool_file_of_linux_cannot_shrink() {
        let fd = RawPool::create_shm_fd().unwrap();
        let file = File::from(fd);
        file.set_len(8192).unwrap();

        assert!(file.set_len(4096).is_err());
        assert!(file.set_len(16384).is_ok());
    }
}

impl Drop for RawPool {
    fn drop(&mut self) {
        self.pool.destroy();
    }
}

#[derive(Debug)]
struct ShmPoolData;

impl ObjectData for ShmPoolData {
    fn event(
        self: Arc<Self>,
        _: &wayland_client::backend::Backend,
        _: wayland_client::backend::protocol::Message<wayland_client::backend::ObjectId, OwnedFd>,
    ) -> Option<Arc<(dyn ObjectData + 'static)>> {
        unreachable!("wl_shm_pool has no events")
    }

    fn destroyed(&self, _: wayland_client::backend::ObjectId) {}
}
