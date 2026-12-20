"""Pinned IronRDP 0.6.0 extension. Each insertion must match exactly once."""
from pathlib import Path


def patch(folder, replace):
    client = folder / "src/client/mod.rs"
    compositor = folder / "src/compositor.rs"

    def before(anchor, code):
        replace(client, anchor, code + anchor)

    before("mod held;", "mod direct;\n")
    (client.parent / "direct.rs").write_text(
        Path(__file__).with_name("direct.rs.in").read_text(encoding="utf8"),
        encoding="utf8", newline="\n",
    )
    trait = "pub trait GraphicsPipelineHandler: Send {\n"
    replace(client, trait, trait + """
    /// Opt into full-desktop AVC420 coverage checks before decoding.
    fn direct_enabled(&self) -> bool {
        false
    }

    /// Discard pending and published pixels and start from opaque black. This
    /// concerns presentation only: ResetGraphics preserves H.264 references.
    fn on_direct_reset(&mut self) {}

    /// Accept an AVC420 access unit without EGFX metadata. Nonempty regions
    /// use identical absolute source and surface coordinates. When empty,
    /// copy from decoded origin to dest. Right and bottom are exclusive.
    /// Dimensions describe the visible output. Validate the decoded picture before accepting.
    /// Returning true commits this channel to direct rendering until close. A subsequent
    /// refusal or unsupported operation is fatal: the CPU surface and decoder are stale.
    fn on_direct_avc420(&mut self, _surface_id: u16, _data: &[u8], _width: u32, _height: u32,
                        _dest: &ExclusiveRectangle, _regions: &[ExclusiveRectangle]) -> bool {
        false
    }

""")
    before("    current_frame_id: Option<u32>,", "    direct: direct::State,\n")
    before("            current_frame_id: None,", "            direct: direct::State::default(),\n")
    before("        self.compositor.reset_protocol();", "        self.direct = direct::State::default();\n")
    replace(client, "    pub fn request_protocol_reset(&mut self) -> Option<GfxPdu> {\n        if !self.is_active() {",
            "    pub fn request_protocol_reset(&mut self) -> Option<GfxPdu> {\n        if self.direct.active || !self.is_active() {")
    before("        self.pending_output_reset = output_size;", "        self.direct.output = output_size;\n")
    before("        self.compositor.create_surface(surface_id, width, height, pixel_format);",
           "        self.direct.unmap(surface_id);\n")
    before("            self.compositor.delete_surface(surface_id);", "            self.direct.unmap(surface_id);\n")
    before("            self.compositor.map_surface(surface_id, origin_x, origin_y);",
           "            self.direct.desktop = (origin_x == 0 && origin_y == 0).then_some(surface_id);\n")
    before("            self.compositor.map_surface_scaled(", "            self.direct.unmap(pdu.surface_id);\n")
    before("            self.compositor\n                .map_surface_to_window(", "            self.direct.unmap(surface_id);\n")

    before("        match pdu {\n            GfxPdu::CapabilitiesConfirm(confirm) => {", """
        if self.direct.active && !self.direct_supported(&pdu) {
            return Err(pdu_other_err!("unsupported operation after direct AVC420"));
        }
""")
    before("            self.handler.on_reset_graphics(width, height);",
           "            self.reset_direct_output();\n")
    before("            self.handler.on_surface_deleted(surface_id);",
           "            self.reset_direct_output();\n")
    replace(client, "                self.handle_create_surface(create.surface_id, create.width, create.height, create.pixel_format);",
            """                self.handle_create_surface(create.surface_id, create.width, create.height, create.pixel_format);
                if self.direct.active && !self.compositor.has_surface(create.surface_id) {
                    return Err(pdu_other_err!("direct surface allocation rejected"));
                }
                self.reset_direct_output();""")
    before("            self.handler.on_surface_mapped(surface_id, origin_x, origin_y);",
           """            // Mapping marks the entire CPU surface dirty even without a following picture.
            if self.direct.active {
                self.compositor.discard_direct_frame();
            }
""")
    before("        let behind_held_commands = !self.releasing && !self.held.is_empty();\n\n        // Taken before the decoder borrows `self`, and put back once the picture is painted.", """
        if self.try_direct_avc420(surface_id, dest_rect, &stream) {
            return Ok(());
        }
        if self.direct.active {
            return Err(pdu_other_err!("incomplete or refused direct AVC420 picture"));
        }
""")
    before("\n            self.drop_update(pdu.codec_id, pdu.surface_id, pdu.bitmap_data.len(), &error);",
           "\n            if self.direct.active {\n                return Err(error);\n            }")
    replace(client, "            if self.state == ClientState::Resetting {\n                self.state = ClientState::Closed;",
            "            if self.direct.active || self.state == ClientState::Resetting {\n                self.state = ClientState::Closed;")

    anchor = "    pub(crate) fn end_frame(&mut self) {"
    replace(compositor, anchor, anchor + """
        self.finish_frame(true);
    }

    // Direct output supersedes all pending damage, including the initial map.
    pub(crate) fn discard_direct_frame(&mut self) {
        self.finish_frame(false);
        drop(self.drain_output());
    }

    fn finish_frame(&mut self, materialize: bool) {""")
    replace(compositor, "        for dirty in frame {\n            self.materialize(&dirty);",
            "        if !materialize {\n            return;\n        }\n        for dirty in frame {\n            self.materialize(&dirty);")
