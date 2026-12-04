package eu.trahe.candelabra.ui

import java.io.File
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The protocol's golden files (crates/eulumdat-app/tests/golden) read with no kind unknown: every kind the gallery shows, every patch of its script. */
class GoldenTest {
    private fun golden(name: String): JSONObject {
        // (the test runs in EulumdatAndroid/app)
        val file = listOf("../../crates/eulumdat-app/tests/golden/$name", "../crates/eulumdat-app/tests/golden/$name")
            .map(::File).first { it.exists() }
        return JSONObject(file.readText())
    }

    @Test
    fun the_protocol_is_the_renderers() {
        assertEquals(RENDERER_PROTOCOL.toLong(), golden("gallery.snapshot.json").count("protocol"))
    }

    @Test
    fun every_kind_of_the_gallery_is_known() {
        val snap = golden("gallery.snapshot.json")
        val kinds = snap.strings("kinds")
        assertEquals(24, kinds.size)
        for (k in kinds) assertTrue("unknown kind $k", NodeKind.of(k) != NodeKind.Unknown)
        val seen = mutableSetOf<String>()
        val tabs = snap.obj("tabs")
        for (tab in tabs.keys()) {
            val patch = UIPatch(tabs.getJSONObject(tab))
            for (node in patch.changed) {
                assertTrue("${node.id}: ${node.kindName}", node.kind != NodeKind.Unknown)
                seen += node.kindName
            }
        }
        for (n in snap.arr("dialog").objects().mapNotNull(UINode::of)) seen += n.kindName
        // every kind of v1 is in the gallery
        assertEquals(kinds.toSet(), seen)
    }

    @Test
    fun every_patch_of_the_script_reads() {
        val script = golden("gallery.script.json")
        val steps = script.arr("steps").objects()
        assertTrue(steps.size >= 20)
        for (step in steps) {
            val reply = UIReply.decode(JSONObject().put("patch", step.obj("patch")).put("effects", step.arr("effects")).toString())
            assertTrue(reply != null)
            for (node in reply!!.patch.changed) assertTrue(node.kind != NodeKind.Unknown)
            for (e in reply.effects) assertTrue(e.fx.isNotEmpty())
        }
    }
}
