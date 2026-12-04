// A screen drawn from its node table: one composable per node kind. Every
// kind of protocol v1 has its branch (no default: a new kind must not compile
// unhandled); an unknown kind in a newer tree is drawn as nothing.
package eu.trahe.candelabra.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Divider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ScrollableTabRow
import androidx.compose.material3.Tab
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.testTag
import androidx.compose.ui.semantics.testTagsAsResourceId
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

/** Inside a grid's cell: a field shows its name over it, as wide as the cell (a row inside ends that). */
val LocalInForm = compositionLocalOf { false }

/** The whole screen, scrolling (a screen with a split lays its two parts out itself). */
@Composable
fun ScreenView(store: ScreenStore, modifier: Modifier = Modifier, skip: Set<String> = emptySet()) {
    val root = store.node(store.rootId) ?: return
    Column(modifier.verticalScroll(rememberScrollState()).padding(12.dp)) {
        NodeView(store, root.id, skip)
    }
}

/** One node by its id (nothing while it is not there yet). */
@Composable
fun NodeView(store: ScreenStore, id: String, skip: Set<String> = emptySet()) {
    if (id in skip) return
    val node = store.node(id) ?: return
    val dim = if (node.enabled) Modifier else Modifier.alpha(0.45f)
    Column(dim.semantics { testTag = node.id; if (node.help.isNotEmpty()) contentDescription = node.help }) {
        when (node.kind) {
            NodeKind.Screen -> ScreenNode(store, node, skip)
            NodeKind.Split -> SplitNode(store, node, skip)
            NodeKind.Section -> SectionNode(store, node, skip)
            NodeKind.Stack -> StackNode(store, node, skip)
            NodeKind.Tabs -> TabsNode(store, node, skip)
            NodeKind.ListKind -> ListNode(store, node, skip)
            NodeKind.Divider -> Divider(Modifier.padding(vertical = 6.dp))
            NodeKind.Number -> NumberNode(store, node)
            NodeKind.Choice -> ChoiceNode(store, node)
            NodeKind.Toggle -> ToggleNode(store, node)
            NodeKind.Text -> TextNode(store, node)
            NodeKind.TextArea -> TextAreaNode(store, node)
            NodeKind.Button -> ButtonNode(store, node)
            NodeKind.FilePick -> FilePickNode(store, node)
            NodeKind.Label -> LabelNode(node)
            NodeKind.Value -> ValueNode(node)
            NodeKind.Notice -> NoticeNode(store, node)
            NodeKind.Progress -> ProgressNode(store, node)
            NodeKind.Table -> TableNode(store, node)
            NodeKind.Card -> CardNode(store, node)
            NodeKind.Document -> DocumentNode(node)
            NodeKind.Graphic -> GraphicNode(store, node)
            NodeKind.Viewport -> ViewportNode(node)
            NodeKind.Dialog -> DialogNode(store, node, skip)
            NodeKind.Unknown -> {}
        }
    }
}

@Composable
private fun Children(store: ScreenStore, node: UINode, skip: Set<String>) {
    for (child in node.children) NodeView(store, child, skip)
}

@Composable
private fun ScreenNode(store: ScreenStore, node: UINode, skip: Set<String>) {
    val title = node.p.str("title")
    val actions = node.actions
    if (title.isNotEmpty() || actions.isNotEmpty()) {
        Row(Modifier.fillMaxWidth().padding(bottom = 8.dp)) {
            Text(title, style = MaterialTheme.typography.titleLarge, modifier = Modifier.weight(1f))
            for (a in actions) {
                TextButton(onClick = { store.press(node.id, a.id) }, enabled = a.enabled) {
                    Text(listOf(a.icon, a.title).filter { it.isNotEmpty() }.joinToString(" "))
                }
            }
        }
    }
    // (dialogs over the rest)
    for (child in node.children) {
        val c = store.node(child) ?: continue
        if (c.kind != NodeKind.Dialog) NodeView(store, child, skip)
    }
    for (child in node.children) {
        val c = store.node(child) ?: continue
        if (c.kind == NodeKind.Dialog) NodeView(store, child, skip)
    }
}

/** Side and main beside each other where there is room, else one under the other. */
@Composable
private fun SplitNode(store: ScreenStore, node: UINode, skip: Set<String>) {
    val side = node.children.getOrNull(0)
    val main = node.children.getOrNull(1)
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        if (maxWidth > 760.dp) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Column(Modifier.width(320.dp)) { side?.let { NodeView(store, it, skip) } }
                Column(Modifier.weight(1f)) { main?.let { NodeView(store, it, skip) } }
            }
        } else {
            Column {
                side?.let { NodeView(store, it, skip) }
                Spacer(Modifier.padding(6.dp))
                main?.let { NodeView(store, it, skip) }
            }
        }
    }
}

@Composable
private fun SectionNode(store: ScreenStore, node: UINode, skip: Set<String>) {
    val collapsible = node.p.bool("collapsible")
    val kept = node.p.has("open") && !node.p.isNull("open")
    var ownOpen by rememberSaveable(node.id) { mutableStateOf(node.p.bool("start_open", true)) }
    val open = if (!collapsible) true else if (kept) node.p.bool("open") else ownOpen
    Column(Modifier.fillMaxWidth().padding(vertical = 6.dp)) {
        Row(Modifier.fillMaxWidth()) {
            Text(
                node.label.uppercase(),
                style = MaterialTheme.typography.labelLarge,
                fontWeight = FontWeight.SemiBold,
                modifier = Modifier.weight(1f).padding(vertical = 4.dp),
            )
            if (collapsible) {
                TextButton(onClick = {
                    if (kept) store.send { UIEvent.open(it, node.id, !open) } else ownOpen = !ownOpen
                }) { Text(if (open) "−" else "+") }
            }
        }
        if (open) Children(store, node, skip)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun StackNode(store: ScreenStore, node: UINode, skip: Set<String>) {
    val gap = if (node.p.bool("tight")) 4.dp else 8.dp
    when (node.p.str("axis")) {
        "row" -> CompositionLocalProvider(LocalInForm provides false) {
            if (node.p.bool("wrap")) {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(gap), verticalArrangement = Arrangement.spacedBy(gap)) {
                    Children(store, node, skip)
                }
            } else {
                Row(horizontalArrangement = Arrangement.spacedBy(gap)) { Children(store, node, skip) }
            }
        }
        "grid" -> {
            val min = (node.p.num("min_column") ?: 160.0).dp
            BoxWithConstraints(Modifier.fillMaxWidth()) {
                val columns = maxOf(1, (maxWidth / min).toInt())
                CompositionLocalProvider(LocalInForm provides true) {
                    Column(verticalArrangement = Arrangement.spacedBy(gap)) {
                        for (row in node.children.chunked(columns)) {
                            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(gap)) {
                                for (child in row) Column(Modifier.weight(1f)) { NodeView(store, child, skip) }
                                repeat(columns - row.size) { Spacer(Modifier.weight(1f)) }
                            }
                        }
                    }
                }
            }
        }
        else -> Column(verticalArrangement = Arrangement.spacedBy(gap)) { Children(store, node, skip) }
    }
}

@Composable
private fun TabsNode(store: ScreenStore, node: UINode, skip: Set<String>) {
    val options = node.options
    val value = node.p.str("value")
    val index = options.indexOfFirst { it.key == value }.coerceAtLeast(0)
    if (options.isNotEmpty()) {
        ScrollableTabRow(selectedTabIndex = index, edgePadding = 0.dp) {
            options.forEachIndexed { i, o ->
                Tab(
                    selected = i == index,
                    enabled = o.enabled,
                    onClick = { if (o.key != value) store.change(node.id, o.key) },
                    text = { Text(listOf(o.icon, o.label).filter { it.isNotEmpty() }.joinToString(" ")) },
                )
            }
        }
    }
    Column(Modifier.padding(top = 8.dp)) { Children(store, node, skip) }
}

@Composable
private fun ListNode(store: ScreenStore, node: UINode, skip: Set<String>) {
    if (node.children.isEmpty()) {
        val empty = node.p.str("empty")
        if (empty.isNotEmpty()) Text(empty, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        return
    }
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) { Children(store, node, skip) }
}

@OptIn(androidx.compose.ui.ExperimentalComposeUiApi::class)
@Composable
private fun DialogNode(store: ScreenStore, node: UINode, skip: Set<String>) {
    val dismissable = node.p.bool("dismissable", true)
    val actions = node.actions
    AlertDialog(
        // (a dialog is a window of its own: the node ids as resource ids there too)
        modifier = Modifier.semantics { testTagsAsResourceId = true; testTag = node.id },
        onDismissRequest = { if (dismissable) store.send { UIEvent.dismiss(it, node.id) } },
        title = { if (node.label.isNotEmpty()) Text(node.label) },
        text = { Column(Modifier.verticalScroll(rememberScrollState())) { Children(store, node, skip) } },
        confirmButton = {
            Row {
                for (a in actions) {
                    TextButton(onClick = { store.press(node.id, a.id) }, enabled = a.enabled) { Text(a.title) }
                }
                if (actions.isEmpty() && dismissable) {
                    TextButton(onClick = { store.send { UIEvent.dismiss(it, node.id) } }) { Text("✕") }
                }
            }
        },
    )
}

/** A view drawn by an engine of its own: not on this platform yet (the parity page says so). */
@Composable
private fun ViewportNode(node: UINode) {
    Text(
        "[${node.p.str("engine")}]",
        style = MaterialTheme.typography.bodySmall,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        modifier = Modifier.padding(8.dp),
    )
}

/** The node's tone as a colour (a notice's, a value's). */
@Composable
fun toneColor(tone: Tone) = when (tone) {
    Tone.Normal -> MaterialTheme.colorScheme.onSurface
    Tone.Muted -> MaterialTheme.colorScheme.onSurfaceVariant
    Tone.Accent -> MaterialTheme.colorScheme.primary
    Tone.Good -> androidx.compose.ui.graphics.Color(0xFF2E7D32)
    Tone.Warning -> androidx.compose.ui.graphics.Color(0xFFB26A00)
    Tone.Error -> MaterialTheme.colorScheme.error
}

/** Remembered per node id: a value that lives as long as the node's view. */
@Composable
fun <T> rememberFor(id: String, init: () -> T) = remember(id) { mutableStateOf(init()) }
