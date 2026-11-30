/*
 * niepce - npc_craw/pipeline/rt.rs
 *
 * Copyright (C) 2023-2026 Hubert Figuière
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

/*! RawTherapee engine pipeline */

use gegl::Node as GeglNode;

use npc_fwk::gdk_pixbuf;

use npc_engine::{
    NiepcePropertyBag, NiepcePropertySet, RenderError, catalog::NiepcePropertyIdx as Npi,
};
use npc_fwk::toolkit::ImageBitmap;
use npc_fwk::{dbg_out, err_out, on_err_out};

pub(crate) struct RtPipeline(rtengine::RtEngine);

lazy_static::lazy_static! {
    static ref PROPERTIES: NiepcePropertySet = NiepcePropertySet::from([
        Npi::TiffOrientation,
        Npi::NiepceIsRaw,
        Npi::NiepcePp3ForRaw,
        Npi::NiepcePp3ForRawFile,
        Npi::NiepcePp3ForJpeg,
        Npi::NiepcePp3ForJpegFile,
    ]);
}

impl RtPipeline {
    pub(crate) fn new() -> Self {
        // HACK warning. Some weird bug cause libraw to malfunction.
        // A static table for TIFF parsing,
        // `LibRaw::tagtype_dataunit_bytes`, seems to be improperly
        // initialised causing LibRaw IO error.  Analysis show that
        // loading the GeglNode that uses libraw will fix that even
        // for rtengine.
        //
        // This is the workaround: load the gegl:raw-load node.
        let node = GeglNode::new();
        let _ = node.new_child(Some("gegl:raw-load"), &[]);
        // end of hack.
        Self(rtengine::RtEngine::new())
    }

    pub(crate) fn interesting_properties() -> &'static NiepcePropertySet {
        &PROPERTIES
    }
}

impl super::Pipeline for RtPipeline {
    fn output_width(&self) -> u32 {
        self.0.width() as u32
    }

    fn output_height(&self) -> u32 {
        self.0.height() as u32
    }

    fn rendered_image(&self) -> Result<ImageBitmap, RenderError> {
        dbg_out!("Rt: rendering");
        self.0
            .process()
            .inspect_err(|err| {
                err_out!("Rt processing error {err}");
            })
            .map_err(|err| RenderError::Engine(err.to_string()))
    }

    // Rt doesn't care about orientation.
    fn reload(&self, path: &str, props: NiepcePropertyBag) {
        on_err_out!(self.0.set_file(path, props));
    }

    fn set_placeholder(&self, _placeholder: gdk_pixbuf::Pixbuf) {}
}
