// The controls of protocol v1. A control shows the user's own input while
// they are at it (focus, a held slider, an event not yet answered) and the
// node again after that; numbers are never formatted or parsed here.
package eu.trahe.candelabra.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay

/** The shell's file dialog: (node, accept, multiple) → the picked files come as `file` events on that node. */
fun interface FilePicker {
    fun pick(store: ScreenStore, node: String, accept: List<String>, multiple: Boolean)
}

val LocalFilePicker = compositionLocalOf<FilePicker?> { null }

/** "#rrggbb" or "#rrggbbaa" as a colour; null when empty or none. */
fun colorOf(text: String): Color? {
    if (!text.startsWith("#")) return null
    val hex = text.substring(1)
    return try {
        when (hex.length) {
            6 -> Color(0xFF000000 or hex.toLong(16))
            8 -> {
                val v = hex.toLong(16)
                Color(((v and 0xFF) shl 24) or (v shr 8))
            }
            else -> null
        }
    } catch (e: NumberFormatException) { null }
}

@Composable
private fun Named(node: UINode, content: @Composable () -> Unit) {
    val inForm = LocalInForm.current
    if (node.label.isEmpty()) { content(); return }
    if (inForm) {
        Column(Modifier.fillMaxWidth()) {
            Text(node.label, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            content()
        }
    } else {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(node.label, style = MaterialTheme.typography.bodyMedium)
            Box(Modifier.weight(1f, fill = false)) { content() }
        }
    }
}

@Composable
fun NumberNode(store: ScreenStore, node: UINode) {
    val p = node.p
    val unit = p.str("unit")
    when (p.str("widget")) {
        "slider" -> {
            val min = (p.num("min") ?: 0.0).toFloat()
            val max = (p.num("max") ?: 1.0).toFloat().coerceAtLeast(min + 1e-6f)
            val step = p.num("step")?.toFloat() ?: 0f
            var held by remember(node.id) { mutableStateOf<Float?>(null) }
            val shown = held ?: (p.num("value") ?: 0.0).toFloat()
            Column(Modifier.fillMaxWidth()) {
                Row(Modifier.fillMaxWidth()) {
                    Text(node.label, style = MaterialTheme.typography.bodyMedium, modifier = Modifier.weight(1f))
                    Text(listOf(p.str("text"), unit).filter { it.isNotEmpty() }.joinToString(" "), style = MaterialTheme.typography.bodyMedium)
                }
                val steps = if (step > 0f) (((max - min) / step).toInt() - 1).coerceIn(0, 200) else 0
                Slider(
                    value = shown.coerceIn(min, maxOf(min, max)),
                    onValueChange = { v ->
                        val snapped = if (step > 0f) (min + Math.round((v - min) / step) * step).coerceIn(min, maxOf(min, max)) else v
                        held = snapped
                        if (p.bool("live")) store.sendLatest(node.id) { UIEvent.change(it, node.id, snapped.toDouble(), live = true) }
                    },
                    onValueChangeFinished = {
                        held?.let { v -> store.change(node.id, v.toDouble()) }
                        held = null
                    },
                    valueRange = min..max,
                    steps = if (steps in 1..100) steps else 0,
                    enabled = node.enabled,
                )
            }
        }
        "stepper" -> Named(node) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                val value = p.num("value") ?: 0.0
                val step = p.num("step") ?: 1.0
                OutlinedButton(onClick = { store.change(node.id, (value - step).coerceAtLeast(p.num("min") ?: Double.NEGATIVE_INFINITY)) }, enabled = node.enabled) { Text("−") }
                Text(listOf(p.str("text"), unit).filter { it.isNotEmpty() }.joinToString(" "), modifier = Modifier.padding(horizontal = 10.dp))
                OutlinedButton(onClick = { store.change(node.id, (value + step).coerceAtMost(p.num("max") ?: Double.POSITIVE_INFINITY)) }, enabled = node.enabled) { Text("+") }
            }
        }
        else -> FieldOf(store, node, text = p.str("text"), numeric = true, suffix = unit)
    }
}

/** A text field that keeps what is typed while it has the focus and sends it when left or on Enter. */
@Composable
private fun FieldOf(store: ScreenStore, node: UINode, text: String, numeric: Boolean, suffix: String = "") {
    val p = node.p
    var draft by remember(node.id) { mutableStateOf(text) }
    var focused by remember(node.id) { mutableStateOf(false) }
    var sentAt by remember(node.id) { mutableStateOf(0L) }
    // (what went last: Done and leaving the field must not send it twice)
    var sent by remember(node.id) { mutableStateOf<String?>(null) }
    val focus = LocalFocusManager.current
    val error = p.str("error")
    // the node again when the user is not at it (and the last send was answered)
    if (!focused && store.ack >= sentAt && draft != text && error.isEmpty()) draft = text
    val live = p.bool("live")
    val debounce = (p.num("debounce_ms") ?: 400.0).toLong()
    if (live && focused) {
        LaunchedEffect(draft) {
            delay(debounce)
            if (draft != text) store.change(node.id, draft)
        }
    }
    fun commit() {
        if (draft != text && draft != sent) {
            store.change(node.id, draft)
            sent = draft
            sentAt = store.ack + 1
        }
    }
    if (!focused && draft == text) sent = null
    Named(node) {
        OutlinedTextField(
            value = draft,
            onValueChange = { draft = it },
            singleLine = true,
            enabled = node.enabled,
            isError = error.isNotEmpty(),
            placeholder = { if (p.str("placeholder").isNotEmpty()) Text(p.str("placeholder")) },
            suffix = { if (suffix.isNotEmpty()) Text(suffix) },
            supportingText = { if (error.isNotEmpty()) Text(error) },
            keyboardOptions = KeyboardOptions(
                keyboardType = if (numeric) KeyboardType.Decimal else KeyboardType.Text,
                imeAction = ImeAction.Done,
            ),
            // Done: the value goes and the keyboard closes
            keyboardActions = KeyboardActions(onDone = { commit(); focus.clearFocus() }),
            modifier = Modifier.fillMaxWidth().onFocusChanged { f ->
                if (focused && !f.isFocused) commit()
                focused = f.isFocused
            },
        )
    }
}

@Composable
fun TextNode(store: ScreenStore, node: UINode) = FieldOf(store, node, text = node.p.str("value"), numeric = false)

@Composable
fun TextAreaNode(store: ScreenStore, node: UINode) {
    val p = node.p
    val text = p.str("text")
    var draft by remember(node.id) { mutableStateOf(text) }
    var focused by remember(node.id) { mutableStateOf(false) }
    if (!focused && draft != text) draft = text
    val debounce = (p.num("debounce_ms") ?: 400.0).toLong()
    LaunchedEffect(draft) {
        if (draft != text) {
            delay(debounce)
            store.change(node.id, draft)
        }
    }
    val rows = (p.num("rows") ?: 6.0).toInt().coerceIn(2, 40)
    Column(Modifier.fillMaxWidth()) {
        if (node.label.isNotEmpty()) Text(node.label, style = MaterialTheme.typography.labelMedium)
        OutlinedTextField(
            value = draft,
            onValueChange = { draft = it },
            enabled = node.enabled,
            minLines = rows,
            maxLines = rows,
            textStyle = if (p.bool("mono")) MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace) else MaterialTheme.typography.bodyMedium,
            placeholder = { if (p.str("placeholder").isNotEmpty()) Text(p.str("placeholder")) },
            modifier = Modifier.fillMaxWidth().onFocusChanged { focused = it.isFocused },
        )
        for (d in p.arr("diagnostics").objects()) {
            val tone = if (d.str("level") == "error") MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onSurfaceVariant
            Text("${d.count("line")}: ${d.str("message")}", color = tone, style = MaterialTheme.typography.bodySmall)
        }
    }
}

@Composable
fun ToggleNode(store: ScreenStore, node: UINode) {
    val value = node.p.bool("value")
    Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.clickable(enabled = node.enabled) { store.change(node.id, !value) }) {
        if (node.p.str("widget") == "switch") {
            Switch(checked = value, onCheckedChange = { store.change(node.id, it) }, enabled = node.enabled)
        } else {
            Checkbox(checked = value, onCheckedChange = { store.change(node.id, it) }, enabled = node.enabled)
        }
        Text(node.label, modifier = Modifier.padding(start = 4.dp))
    }
}

@OptIn(ExperimentalLayoutApi::class, ExperimentalMaterial3Api::class)
@Composable
fun ChoiceNode(store: ScreenStore, node: UINode) {
    val p = node.p
    val options = node.options
    val multi = p.bool("multi")
    val values = p.strings("values")
    val value = p.str("value")
    fun chosen(key: String) = if (multi) key in values else key == value
    fun pick(key: String) {
        if (multi) {
            val next = if (key in values) values - key else values + key
            store.change(node.id, next)
        } else if (key != value) {
            store.change(node.id, key)
        }
    }
    when (if (multi && p.str("widget") == "menu") "chips" else p.str("widget")) {
        "segmented", "chips" -> Named(node) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                for (o in options) {
                    FilterChip(
                        selected = chosen(o.key),
                        onClick = { pick(o.key) },
                        enabled = node.enabled && o.enabled,
                        leadingIcon = colorOf(o.color)?.let { c -> { Box(Modifier.size(12.dp).background(c, CircleShape)) } },
                        label = { Text(listOf(o.icon, o.label).filter { it.isNotEmpty() }.joinToString(" ")) },
                    )
                }
            }
        }
        "radio" -> Column {
            if (node.label.isNotEmpty()) Text(node.label, style = MaterialTheme.typography.labelMedium)
            for (o in options) {
                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.clickable(enabled = node.enabled && o.enabled) { pick(o.key) }) {
                    RadioButton(selected = chosen(o.key), onClick = { pick(o.key) }, enabled = node.enabled && o.enabled)
                    Text(o.label)
                }
            }
        }
        else -> Named(node) {
            var open by remember(node.id) { mutableStateOf(false) }
            val current = options.firstOrNull { it.key == value }
            Box {
                OutlinedButton(onClick = { open = true }, enabled = node.enabled) {
                    Text((current?.let { listOf(it.icon, it.label).filter { s -> s.isNotEmpty() }.joinToString(" ") } ?: value) + " ▾")
                }
                DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
                    MenuItems(options) { key -> open = false; pick(key) }
                }
            }
        }
    }
}

/** Menu items with their groups' names above the first of each. */
@Composable
fun MenuItems(options: List<UIOption>, onPick: (String) -> Unit) {
    var group = ""
    for (o in options) {
        if (o.group.isNotEmpty() && o.group != group) {
            Text(o.group, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(horizontal = 12.dp, vertical = 4.dp))
        }
        group = o.group
        DropdownMenuItem(
            text = { Text(listOf(o.icon, o.label).filter { it.isNotEmpty() }.joinToString(" ")) },
            onClick = { onPick(o.key) },
            enabled = o.enabled,
        )
    }
}

@Composable
fun ButtonNode(store: ScreenStore, node: UINode) {
    val p = node.p
    val title = listOf(p.str("icon"), p.str("title")).filter { it.isNotEmpty() }.joinToString(" ")
    val menu = node.menu
    val confirm = p.str("confirm")
    var asking by remember(node.id) { mutableStateOf(false) }
    var open by remember(node.id) { mutableStateOf(false) }
    if (asking) LaunchedEffect(Unit) { delay(4000); asking = false }
    val onClick: () -> Unit = {
        when {
            menu.isNotEmpty() -> open = true
            confirm.isNotEmpty() && !asking -> asking = true
            else -> { asking = false; store.press(node.id) }
        }
    }
    val label = if (asking) confirm else title + if (menu.isNotEmpty()) " ▾" else ""
    Box {
        when (if (asking) "danger" else p.str("style")) {
            "primary" -> Button(onClick = onClick, enabled = node.enabled) { Text(label) }
            "danger" -> Button(onClick = onClick, enabled = node.enabled,
                colors = ButtonDefaults.buttonColors(containerColor = MaterialTheme.colorScheme.error)) { Text(label) }
            "link", "plain" -> TextButton(onClick = onClick, enabled = node.enabled) { Text(label) }
            else -> OutlinedButton(onClick = onClick, enabled = node.enabled) { Text(label) }
        }
        if (menu.isNotEmpty()) {
            DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
                MenuItems(menu) { key -> open = false; store.press(node.id, key) }
            }
        }
    }
}

@Composable
fun FilePickNode(store: ScreenStore, node: UINode) {
    val picker = LocalFilePicker.current
    val p = node.p
    OutlinedButton(
        onClick = { picker?.pick(store, node.id, p.strings("accept"), p.bool("multiple")) },
        enabled = node.enabled && picker != null,
    ) { Text("📂 " + p.str("title").ifEmpty { node.label }) }
}

/** The width a value or a label of a card takes at most. */
internal val ReadableWidth = Modifier.width(560.dp)
