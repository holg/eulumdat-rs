// The output kinds of protocol v1: texts, values, notices, progress, tables,
// cards and documents.
package eu.trahe.candelabra.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusDirection
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp

@Composable
fun LabelNode(node: UINode) {
    val text = node.p.str("text")
    val style = when (node.p.str("style")) {
        "title" -> MaterialTheme.typography.titleLarge
        "heading" -> MaterialTheme.typography.titleMedium
        "caption" -> MaterialTheme.typography.bodySmall
        "mono" -> MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace)
        else -> MaterialTheme.typography.bodyMedium
    }
    val color = if (node.p.str("style") == "caption" && node.tone == Tone.Normal) MaterialTheme.colorScheme.onSurfaceVariant else toneColor(node.tone)
    Text(text, style = style, color = color, modifier = Modifier.padding(vertical = 2.dp))
}

@Composable
fun ValueNode(node: UINode) {
    val p = node.p
    val shown = listOf(p.str("text"), p.str("unit")).filter { it.isNotEmpty() }.joinToString(" ")
    when (p.str("style")) {
        "big" -> Column(Modifier.padding(vertical = 4.dp)) {
            if (node.label.isNotEmpty()) Text(node.label, style = MaterialTheme.typography.labelMedium)
            Text(shown, style = MaterialTheme.typography.displaySmall, color = toneColor(node.tone))
            if (p.str("detail").isNotEmpty()) Text(p.str("detail"), style = MaterialTheme.typography.bodySmall)
        }
        "card" -> Card(Modifier.padding(2.dp)) {
            Column(Modifier.padding(10.dp)) {
                Text(node.label, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                Text(shown, style = MaterialTheme.typography.titleMedium, color = toneColor(node.tone))
                if (p.str("detail").isNotEmpty()) Text(p.str("detail"), style = MaterialTheme.typography.bodySmall)
            }
        }
        else -> Row(Modifier.fillMaxWidth().padding(vertical = 2.dp)) {
            Text(node.label, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.weight(1f))
            // (a long value shares the row: it took all of it and the name was not drawn)
            Column(Modifier.weight(1.5f, fill = false).padding(start = 8.dp), horizontalAlignment = Alignment.End) {
                Text(shown, style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.SemiBold, color = toneColor(node.tone), textAlign = TextAlign.End)
                if (p.str("detail").isNotEmpty()) Text(p.str("detail"), style = MaterialTheme.typography.bodySmall, textAlign = TextAlign.End)
            }
        }
    }
}

@Composable
fun NoticeNode(store: ScreenStore, node: UINode) {
    val color = toneColor(node.tone)
    Column(
        Modifier.fillMaxWidth().padding(vertical = 4.dp)
            .border(1.dp, color.copy(alpha = 0.5f), RoundedCornerShape(8.dp))
            .background(color.copy(alpha = 0.06f), RoundedCornerShape(8.dp))
            .padding(10.dp),
    ) {
        if (node.label.isNotEmpty()) Text(node.label, fontWeight = FontWeight.SemiBold, color = color)
        Text(node.p.str("text"), style = MaterialTheme.typography.bodyMedium)
        val actions = node.actions
        if (actions.isNotEmpty()) {
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                for (a in actions) TextButton(onClick = { store.press(node.id, a.id) }, enabled = a.enabled) { Text(a.title) }
            }
        }
    }
}

@Composable
fun ProgressNode(store: ScreenStore, node: UINode) {
    val fraction = node.p.num("fraction")
    Column(Modifier.fillMaxWidth().padding(vertical = 4.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(node.p.str("text").ifEmpty { node.label }, style = MaterialTheme.typography.bodySmall, modifier = Modifier.weight(1f))
            if (node.p.bool("cancellable")) TextButton(onClick = { store.press(node.id) }) { Text("✕") }
        }
        if (fraction != null) LinearProgressIndicator(progress = fraction.toFloat().coerceIn(0f, 1f), modifier = Modifier.fillMaxWidth())
        else LinearProgressIndicator(Modifier.fillMaxWidth())
    }
}

@Composable
fun TableNode(store: ScreenStore, node: UINode) {
    val p = node.p
    val columns = p.arr("columns").objects()
    val rows = p.arr("rows").objects()
    val selection = p.strings("selection")
    val selectable = p.bool("selectable")
    val sort = p.str("sort")
    val descending = p.bool("descending")
    if (rows.isEmpty() && p.str("empty").isNotEmpty()) {
        Text(p.str("empty"), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        return
    }
    val width = 120.dp
    Box(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState())) {
        Column {
            // (a table of pairs without names has no heading row)
            if (columns.any { it.str("title").isNotEmpty() }) {
                Row(Modifier.padding(vertical = 4.dp)) {
                    for (c in columns) {
                        val key = c.str("key")
                        val mark = if (sort == key) (if (descending) " ▼" else " ▲") else ""
                        Text(
                            c.str("title") + mark,
                            style = MaterialTheme.typography.labelMedium,
                            fontWeight = FontWeight.SemiBold,
                            textAlign = if (c.str("align") == "end") TextAlign.End else TextAlign.Start,
                            modifier = Modifier.width(width).padding(horizontal = 4.dp).clickable(enabled = c.bool("sortable")) {
                                store.send { UIEvent.sort(it, node.id, key, if (sort == key) !descending else false) }
                            },
                        )
                    }
                }
            }
            for (r in rows) {
                val key = r.str("key")
                val cells = r.strings("cells")
                val chosen = key in selection
                Row(
                    Modifier
                        .background(if (chosen) MaterialTheme.colorScheme.primary.copy(alpha = 0.12f) else MaterialTheme.colorScheme.surface)
                        .clickable(enabled = selectable) { store.send { UIEvent.select(it, node.id, listOf(key)) } }
                        .padding(vertical = 3.dp),
                ) {
                    columns.forEachIndexed { i, c ->
                        val text = cells.getOrElse(i) { "" }
                        val align = if (c.str("align") == "end" || c.bool("numeric")) TextAlign.End else TextAlign.Start
                        if (c.bool("editable")) {
                            CellField(store, node.id, key, c.str("key"), text, c.bool("numeric"), align, Modifier.width(width).padding(horizontal = 4.dp))
                        } else {
                            Text(text, style = MaterialTheme.typography.bodySmall, color = toneColor(Tone.of(r.str("tone"))), textAlign = align,
                                modifier = Modifier.width(width).padding(horizontal = 4.dp))
                        }
                    }
                }
            }
        }
    }
}

/** An editable cell: keeps what is typed while it has the focus, sends it when left or on Enter (never while typing). */
@Composable
private fun CellField(store: ScreenStore, table: String, row: String, column: String, text: String, numeric: Boolean, align: TextAlign, modifier: Modifier) {
    var draft by remember(table, row, column) { mutableStateOf(text) }
    var focused by remember(table, row, column) { mutableStateOf(false) }
    var sent by remember(table, row, column) { mutableStateOf<String?>(null) }
    val focus = LocalFocusManager.current
    if (!focused && draft != text) draft = text
    if (!focused && draft == text) sent = null
    fun commit() {
        if (draft != text && draft != sent) {
            store.send { UIEvent.cell(it, table, row, column, draft) }
            sent = draft
        }
    }
    BasicTextField(
        value = draft,
        onValueChange = { draft = it },
        singleLine = true,
        textStyle = MaterialTheme.typography.bodySmall.copy(textAlign = align, color = MaterialTheme.colorScheme.onSurface),
        keyboardOptions = KeyboardOptions(keyboardType = if (numeric) KeyboardType.Decimal else KeyboardType.Text, imeAction = ImeAction.Next),
        // Enter: the value goes and the cell below takes the typing (as on the other renderers)
        keyboardActions = KeyboardActions(
            onNext = { commit(); if (!focus.moveFocus(FocusDirection.Down)) focus.clearFocus() },
            onDone = { commit(); focus.clearFocus() },
        ),
        modifier = modifier.border(1.dp, MaterialTheme.colorScheme.outlineVariant, RoundedCornerShape(3.dp)).padding(3.dp)
            .onFocusChanged { f -> if (focused && !f.isFocused) commit(); focused = f.isFocused },
    )
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun CardNode(store: ScreenStore, node: UINode) {
    val p = node.p
    val picture = ResRef.of(p.optJSONObject("picture"))
    Card(
        onClick = { store.press(node.id) },
        enabled = node.enabled,
        modifier = Modifier.fillMaxWidth().padding(2.dp),
        colors = CardDefaults.cardColors(),
    ) {
        Column(Modifier.padding(10.dp)) {
            if (picture != null) {
                BoxWithConstraints(Modifier.fillMaxWidth().aspectRatio(16f / 9f)) {
                    val density = LocalDensity.current
                    val w = with(density) { maxWidth.roundToPx() }
                    val h = with(density) { maxHeight.roundToPx() }
                    store.imageGeneration
                    val ink = MaterialTheme.colorScheme.onSurface.toArgb()
                    val image = if (p.str("picture_kind") == "image") store.picture(picture) else store.drawn(picture, w, h, ink)
                    if (image != null) Image(image, contentDescription = node.label, contentScale = ContentScale.Fit, modifier = Modifier.fillMaxWidth().aspectRatio(16f / 9f))
                }
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (p.str("icon").isNotEmpty()) Text(p.str("icon"), modifier = Modifier.padding(end = 6.dp))
                Text(p.str("title"), style = MaterialTheme.typography.titleSmall, modifier = Modifier.weight(1f))
                if (p.str("badge").isNotEmpty()) Text(p.str("badge"), style = MaterialTheme.typography.labelSmall)
            }
            if (p.str("subtitle").isNotEmpty()) Text(p.str("subtitle"), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

@Composable
fun DocumentNode(node: UINode) {
    Text("📄 " + node.p.str("name"), style = MaterialTheme.typography.bodyMedium)
}

internal val NoSpan = SpanStyle()
