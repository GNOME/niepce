/*
 * niepce - library/thumbnail_cache.rs
 *
 * Copyright (C) 2020-2026 Hubert Figuière
 *
 * This program is free software: you can redistribute it and/or modify
 * it under the terms of the GNU General Public License as published by
 * the Free Software Foundation, either version 3 of the License, or
 * (at your option) any later version.
 *
 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
 * GNU General Public License for more details.
 *
 * You should have received a copy of the GNU General Public License
 * along with this program.  If not, see <http://www.gnu.org/licenses/>.
 */

use std::cmp;
use std::fs;
use std::path::{Path, PathBuf};

use crate::catalog;
use crate::catalog::libfile::{FileStatus, LibFile};
use crate::library::notification;
use crate::library::notification::LibNotification::{
    FileStatusChanged, ImageRendered, ThumbnailLoaded,
};
use crate::library::notification::{FileStatusChange, LcChannel};
use crate::library::previewer::RenderError;
use crate::library::previewer::{
    Cache, CacheItemStatus, RenderMsg, RenderParams, RenderSender, RenderType,
};
use npc_fwk::base::Size;
use npc_fwk::log;
use npc_fwk::toolkit;
use npc_fwk::toolkit::ImageBitmap;
use npc_fwk::toolkit::thumbnail::Thumbnail;
use npc_fwk::{dbg_out, err_out, on_err_out};

/// Suffix to add to the stem catalog file name.
const THUMBCACHE_SUFFIX: &str = "-thumbcache";

/// Previewing task
struct Task {
    /// Params for the rendering task
    params: RenderParams,
    /// File to generate thumbnail for.
    file: LibFile,
    processor: Option<RenderSender>,
}

impl Task {
    /// Create a new thumbnailing Task
    pub fn new_thumbnail(file: LibFile, params: RenderParams) -> Self {
        Task {
            params,
            file,
            processor: None,
        }
    }

    pub fn new_rendering(
        file: LibFile,
        params: RenderParams,
        processor: Option<RenderSender>,
    ) -> Self {
        Task {
            params,
            file,
            processor,
        }
    }
}

/// Check the file status (ie is it still present?) and report.
fn check_file_status(id: catalog::LibraryId, path: &Path, sender: &LcChannel) {
    if !path.is_file() {
        log::trace!("file doesn't exist");
        if let Err(err) =
            toolkit::thread_context().block_on(sender.send(FileStatusChanged(FileStatusChange {
                id,
                status: FileStatus::Missing,
            })))
        {
            err_out!("Sending file status change notification failed: {}", err);
        }
    }
}

/// Get a rendered preview
fn get_preview(cache: &Cache, task: &Task, sender: &LcChannel) -> Result<ImageBitmap, RenderError> {
    let libfile = &task.file;
    let filename = libfile.path().to_string_lossy();
    let dimensions = task.params.dimensions;
    let dimension = cmp::max(dimensions.w, dimensions.h);
    let digest = task.params.digest();

    let rel_dest = cache
        .path_for_thumbnail(libfile.path(), libfile.id(), &digest)
        .ok_or(RenderError::CachePath)?;
    let dest = cache.cache_dir().to_path_buf().join(rel_dest);
    log::trace!("Found preview entry {dest:?}");
    if dest.exists() {
        dbg_out!("found {filename} in the cache fs: {dest:?}");
        cache.hit(&filename, &digest);
        return ImageBitmap::from_file(dest)
            .map_err(|err| RenderError::BitmapError(err.to_string()));
    }

    if let Ok(cache_item) = cache.get(&filename, &digest) {
        // cache hit
        log::trace!("thumbnail for {:?} is cached!", filename);
        let target = if cache_item.target.is_relative() {
            cache.cache_dir().to_path_buf().join(cache_item.target)
        } else {
            cache_item.target
        };
        if target.exists() {
            return ImageBitmap::from_file(target)
                .map_err(|err| RenderError::BitmapError(err.to_string()));
        } else {
            dbg_out!("File is missing");
        }
    }

    log::trace!("creating preview for {:?}", filename);
    if let Some(cached_dir) = dest.parent()
        && let Err(err) = fs::create_dir_all(cached_dir)
    {
        err_out!("Coudln't create directories for {:?}: {}", dest, err);
    }

    // Run the pipeline
    if let Some(processor) = &task.processor {
        let sender = sender.clone();
        let rendering = task.params.clone();
        let cache_sender = cache.sender();
        let filename = filename.to_string();
        let id = task.file.id();
        on_err_out!(processor.send(RenderMsg::GetBitmap(Box::new(move |pix| {
            let status = if pix.is_ok() {
                if let Ok(pix) = &pix {
                    on_err_out!(pix.save_png(&dest));
                }
                CacheItemStatus::Ok
            } else {
                CacheItemStatus::Error
            };
            on_err_out!(cache_sender.send(super::previewer::DbMessage::Put(
                filename.clone(),
                dimension,
                rendering.clone(),
                status,
                dest.to_string_lossy().to_string(),
            )));
            if let Err(err) = toolkit::thread_context().block_on(sender.send(ImageRendered(
                notification::ImageRendered { id, image: pix },
            ))) {
                err_out!("Sending image rendered notification failed: {}", err);
            }
        }))));
        Err(RenderError::NoCache)
    } else {
        err_out!("no processor");
        Err(RenderError::NoProcessor)
    }
}

fn get_thumbnail(cache: &Cache, task: &Task, libfile: &LibFile) -> Option<Thumbnail> {
    let filename = libfile.path().to_string_lossy();
    let dimensions = task.params.dimensions;
    let dimension = cmp::max(dimensions.w, dimensions.h);
    let digest = task.params.digest();

    let rel_dest = cache.path_for_thumbnail(libfile.path(), libfile.id(), &digest)?;
    let dest = cache.cache_dir().to_path_buf().join(&rel_dest);
    if dest.exists() {
        cache.hit(&filename, &digest);
        return Thumbnail::load(dest).ok();
    }

    if let Ok(cache_item) = cache.get(&filename, &digest) {
        // cache hit
        dbg_out!("thumbnail for {:?} is cached!", filename);
        let target = if cache_item.target.is_relative() {
            cache.cache_dir().to_path_buf().join(cache_item.target)
        } else {
            cache_item.target
        };
        if cache_item.status != CacheItemStatus::Ok {
            return None;
        } else if target.exists() {
            return Thumbnail::load(dest).ok();
        } else {
            dbg_out!("File is missing");
        }
    }

    log::trace!("creating thumbnail for {:?}", filename);
    if let Some(cached_dir) = dest.parent()
        && let Err(err) = fs::create_dir_all(cached_dir)
    {
        err_out!("Coudln't create directories for {:?}: {}", dest, err);
    }

    let thumbnail = Thumbnail::thumbnail_file(
        libfile.path(),
        dimensions.w,
        dimensions.h,
        Some(libfile.orientation()),
    );
    let status = if let Some(thumbnail) = &thumbnail {
        thumbnail.save_png(&dest);
        CacheItemStatus::Ok
    } else {
        CacheItemStatus::Error
    };
    // If the entry already exist, it will be overridden in the database
    // If we regenerated the entry due to a missing cached file it will
    // be fresh. If it is in an error state then it will be added as such.
    cache.put(
        &filename,
        dimension,
        task.params.clone(),
        status,
        &rel_dest.to_string_lossy(),
    );

    thumbnail
}

enum Request {
    Terminate,
    Task(Vec<Task>),
}

pub struct ThumbnailCache {
    /// Queue to send task
    queue_sender: std::sync::mpsc::Sender<Request>,
}

impl ThumbnailCache {
    pub fn new(dir: &Path, sender: LcChannel) -> Self {
        let (queue_sender, queue) = std::sync::mpsc::channel();
        let cache_dir = PathBuf::from(dir);
        on_err_out!(
            std::thread::Builder::new()
                .name("thumbnail cache".to_string())
                .spawn(move || {
                    Self::main(cache_dir, queue, sender);
                })
        );

        Self { queue_sender }
    }

    pub fn close(&self) {
        on_err_out!(self.queue_sender.send(Request::Terminate));
    }

    /// Build a path for the cache directory based on the catalog path.
    pub fn path_from_catalog(catalog_path: &Path) -> Option<PathBuf> {
        let mut cache_name = catalog_path.file_stem()?.to_os_string();
        cache_name.push(THUMBCACHE_SUFFIX);
        Some(std::path::PathBuf::from(catalog_path.parent()?).join(cache_name))
    }

    fn execute(task: &Task, cache: &Cache, sender: &LcChannel) {
        let libfile = &task.file;
        let id = libfile.id();
        let path = libfile.path();
        // We shall report if the file is missing.
        check_file_status(id, path, sender);

        match task.params.type_ {
            RenderType::Preview => {
                let pix = get_preview(cache, task, sender);
                if pix.is_ok() {
                    dbg_out!("Got the preview from the cache");
                } else {
                    dbg_out!("Didn't get preview from the cache {:?}", pix);
                }
                match pix {
                    Err(RenderError::NoCache) => {}
                    _ => {
                        if let Err(err) = toolkit::thread_context().block_on(sender.send(
                            ImageRendered(notification::ImageRendered { id, image: pix }),
                        )) {
                            err_out!("Sending image rendered notification failed: {}", err);
                        }
                    }
                }
            }
            RenderType::Thumbnail => {
                if let Some(pix) = get_thumbnail(cache, task, libfile) {
                    // notify the thumbnail
                    if let Err(err) = toolkit::thread_context().block_on(sender.send(
                        ThumbnailLoaded(Box::new(notification::Thumbnail { id, pix })),
                    )) {
                        err_out!("Sending thumbnail notification failed: {}", err);
                    }
                } else {
                    err_out!("Failed to get thumbnail for {:?}", path);
                }
            }
        }
    }

    fn main(cache_dir: PathBuf, queue: std::sync::mpsc::Receiver<Request>, sender: LcChannel) {
        let cache = Cache::new(cache_dir);
        cache.initialize();
        dbg_out!("Cache database ready");
        while let Ok(tasks) = queue.recv() {
            match tasks {
                Request::Task(tasks) => {
                    dbg_out!("Parallel thumbnailing of {} files", tasks.len());
                    tasks.iter().for_each(|task| {
                        Self::execute(task, &cache, &sender);
                    })
                }
                Request::Terminate => break,
            }
        }
        log::trace!("thumbnail cache thread terminating");
    }

    /// Request a render.
    pub fn request_render(
        &self,
        file: LibFile,
        params: RenderParams,
        processor: Option<RenderSender>,
    ) {
        on_err_out!(
            self.queue_sender
                .send(Request::Task(vec![Task::new_rendering(
                    file, params, processor
                )]))
        );
    }

    /// Request thumbnails.
    pub fn request(&self, fl: &[LibFile]) {
        on_err_out!(
            self.queue_sender.send(Request::Task(
                fl.iter()
                    .map(|f| Task::new_thumbnail(
                        f.clone(),
                        RenderParams::new_thumbnail(f.id(), Size { w: 160, h: 160 })
                    ))
                    .collect()
            ))
        );
    }
}
