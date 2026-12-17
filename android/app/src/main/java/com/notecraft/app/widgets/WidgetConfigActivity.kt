package com.notecraft.app.widgets

import android.appwidget.AppWidgetManager
import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.notecraft.app.R
import com.notecraft.app.shortcuts.ShortcutActions

private val EditorBg = Color(0xFF1D211F)
private val EditorSurface = Color(0xFF242926)
private val EditorBorder = Color(0xFF38403C)
private val EditorText = Color(0xFFE8E6DF)
private val EditorMuted = Color(0xFFA3ABA4)
private val EditorAccent = Color(0xFF84AC97)
private val EditorContrast = Color(0xFF16201B)

class WidgetConfigActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(android.graphics.Color.TRANSPARENT),
        )
        super.onCreate(savedInstanceState)

        val resultIntent = Intent()
        val appWidgetId = intent?.extras?.getInt(
            AppWidgetManager.EXTRA_APPWIDGET_ID,
            AppWidgetManager.INVALID_APPWIDGET_ID,
        ) ?: AppWidgetManager.INVALID_APPWIDGET_ID
        resultIntent.putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, appWidgetId)
        setResult(RESULT_CANCELED, resultIntent)

        if (appWidgetId == AppWidgetManager.INVALID_APPWIDGET_ID) {
            finish()
            return
        }

        val store = WidgetConfigStore(this)
        val kind = store.resolveKindForWidgetId(appWidgetId)
        val initial = store.loadForWidget(appWidgetId, kind)

        setContent {
            MaterialTheme(
                colorScheme = darkColorScheme(
                    primary = EditorAccent,
                    onPrimary = EditorContrast,
                    background = EditorBg,
                    surface = EditorSurface,
                    onBackground = EditorText,
                    onSurface = EditorText,
                ),
            ) {
                WidgetCustomizerEditor(
                    titleText = "Customize ${kind.displayName}",
                    kind = kind,
                    initial = initial,
                    onSave = { updated ->
                        store.saveForWidget(appWidgetId, kind, updated)
                        WidgetUpdater.refreshWidget(this, appWidgetId, kind)
                        setResult(RESULT_OK, resultIntent)
                        finish()
                    },
                    onCancel = { finish() },
                )
            }
        }
    }
}

private fun drawableForAction(action: String): Int = when (action) {
    ShortcutActions.ACTION_NEW_NOTE -> R.drawable.ic_qs_note
    ShortcutActions.ACTION_DAILY_NOTE -> R.drawable.ic_qs_daily
    ShortcutActions.ACTION_SEARCH -> R.drawable.ic_qs_search
    ShortcutActions.ACTION_NEW_BOARD -> R.drawable.ic_qs_board
    ShortcutActions.ACTION_NEW_DATABASE -> R.drawable.ic_qs_database
    ShortcutActions.ACTION_NEW_FOLDER -> R.drawable.ic_qs_folder
    ShortcutActions.ACTION_TAGS -> R.drawable.ic_qs_tags
    else -> R.drawable.ic_qs_home
}

@Composable
private fun WidgetLivePreview(
    config: WidgetCustomization,
    kind: WidgetKind,
) {
    val clean = config.normalized()
    val widthDp = if (kind == WidgetKind.QUICK_BAR) 260 else 172
    val rows = WidgetGridPlanner.planRows(clean, widthDp, 150)

    val (cardBg, cardBorder, pillBg) = when (clean.themeStyle) {
        WidgetThemeStyle.TRANSPARENT -> Triple(Color.Transparent, Color.Transparent, Color(0xFF242926))
        WidgetThemeStyle.DARK_SLATE -> Triple(Color(0xFF1D211F), Color(0xFF38403C), Color(0xFF242926))
        WidgetThemeStyle.DEEP_FOREST -> Triple(Color(0xFF151E19), Color(0xFF3A5144), Color(0xFF1D2B23))
        WidgetThemeStyle.MINIMAL_OUTLINE -> Triple(Color(0xFF171918), Color(0xFF2E3230), Color(0xFF202321))
    }
    val pillBorder = if (clean.themeStyle == WidgetThemeStyle.TRANSPARENT) EditorBorder else cardBorder

    if (kind == WidgetKind.SINGLE_ACTION) {
        val action = clean.actions.firstOrNull() ?: ShortcutActions.ACTION_NEW_NOTE
        val option = WidgetActionCatalog.optionFor(action)
        val isTransparent = clean.themeStyle == WidgetThemeStyle.TRANSPARENT
        val iconTint = when {
            isTransparent && clean.highlightFirstAction -> EditorAccent
            isTransparent -> Color.White
            clean.highlightFirstAction -> EditorContrast
            else -> EditorAccent
        }
        val badgeBg = when {
            isTransparent -> Color.Transparent
            clean.highlightFirstAction -> EditorAccent
            else -> pillBg
        }
        val badgeBorder = when {
            isTransparent -> Color.Transparent
            clean.highlightFirstAction -> EditorAccent
            else -> cardBorder
        }
        val previewLabelColor = if (isTransparent) Color.White else EditorText
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .background(Color(0xFF141715), RoundedCornerShape(12.dp))
                .border(1.dp, EditorBorder, RoundedCornerShape(12.dp))
                .padding(18.dp),
            contentAlignment = Alignment.Center,
        ) {
            Column(
                modifier = Modifier
                    .size(78.dp)
                    .background(cardBg, RoundedCornerShape(18.dp))
                    .border(1.dp, cardBorder, RoundedCornerShape(18.dp))
                    .padding(4.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center,
            ) {
                Box(
                    modifier = Modifier
                        .size(if (isTransparent) 40.dp else 36.dp)
                        .background(badgeBg, RoundedCornerShape(10.dp))
                        .border(1.dp, badgeBorder, RoundedCornerShape(10.dp)),
                    contentAlignment = Alignment.Center,
                ) {
                    Image(
                        painter = painterResource(drawableForAction(action)),
                        contentDescription = null,
                        colorFilter = ColorFilter.tint(iconTint),
                        modifier = Modifier.size(if (isTransparent) 32.dp else 20.dp),
                    )
                }
                if (clean.showLabels) {
                    Spacer(modifier = Modifier.height(2.dp))
                    Text(
                        text = option?.shortLabel ?: action,
                        color = previewLabelColor,
                        style = MaterialTheme.typography.labelSmall,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
        return
    }

    Box(
        modifier = Modifier
            .fillMaxWidth()
            .background(Color(0xFF141715), RoundedCornerShape(12.dp))
            .border(1.dp, EditorBorder, RoundedCornerShape(12.dp))
            .padding(14.dp),
        contentAlignment = Alignment.Center,
    ) {
        Column(
            modifier = Modifier
                .widthIn(min = 180.dp, max = 300.dp)
                .fillMaxWidth(if (kind == WidgetKind.COMPACT) 0.72f else 1f)
                .background(cardBg, RoundedCornerShape(18.dp))
                .border(1.dp, cardBorder, RoundedCornerShape(18.dp))
                .padding(10.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            if (clean.showHeader) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Row(
                        horizontalArrangement = Arrangement.spacedBy(7.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        modifier = Modifier.weight(1f),
                    ) {
                        Image(
                            painter = painterResource(R.drawable.ic_notecraft_logo),
                            contentDescription = null,
                            modifier = Modifier.size(20.dp),
                        )
                        Column {
                            Text(
                                text = clean.title,
                                color = EditorText,
                                style = MaterialTheme.typography.labelLarge,
                                fontWeight = FontWeight.Bold,
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                            )
                            if (clean.showSubtitle && clean.subtitle.isNotBlank()) {
                                Text(
                                    text = clean.subtitle,
                                    color = EditorMuted,
                                    style = MaterialTheme.typography.labelSmall,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                    }
                    if (clean.showCustomizeButton) {
                        Image(
                            painter = painterResource(R.drawable.ic_widget_settings),
                            contentDescription = null,
                            modifier = Modifier.size(16.dp),
                        )
                    }
                }
            }

            var flatIdx = 0
            rows.forEach { rowActions ->
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    rowActions.forEach { action ->
                        val isPrimary = flatIdx == 0 && clean.highlightFirstAction
                        val option = WidgetActionCatalog.optionFor(action)
                        val label = if (widthDp < 190 && rowActions.size >= 2) {
                            option?.shortLabel ?: action
                        } else {
                            option?.label ?: action
                        }
                        val ink = if (isPrimary) EditorContrast else EditorText
                        Column(
                            modifier = Modifier
                                .weight(1f)
                                .height(46.dp)
                                .background(
                                    if (isPrimary) EditorAccent else pillBg,
                                    RoundedCornerShape(12.dp),
                                )
                                .border(
                                    1.dp,
                                    if (isPrimary) EditorAccent else pillBorder,
                                    RoundedCornerShape(12.dp),
                                )
                                .padding(horizontal = 6.dp, vertical = 4.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.Center,
                        ) {
                            Image(
                                painter = painterResource(drawableForAction(action)),
                                contentDescription = null,
                                colorFilter = ColorFilter.tint(ink),
                                modifier = Modifier.size(17.dp),
                            )
                            if (clean.showLabels) {
                                Spacer(modifier = Modifier.height(2.dp))
                                Text(
                                    text = label,
                                    color = ink,
                                    style = MaterialTheme.typography.labelSmall,
                                    fontWeight = FontWeight.SemiBold,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                        flatIdx += 1
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun WidgetCustomizerEditor(
    titleText: String,
    kind: WidgetKind,
    initial: WidgetCustomization,
    onSave: (WidgetCustomization) -> Unit,
    onCancel: () -> Unit,
) {
    BackHandler(onBack = onCancel)

    var draft by remember(initial) { mutableStateOf(initial.normalized()) }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(EditorBg)
            .windowInsetsPadding(WindowInsets.safeDrawing)
            .verticalScroll(rememberScrollState())
            .padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = titleText,
                    style = MaterialTheme.typography.headlineSmall,
                    color = EditorText,
                    fontWeight = FontWeight.Bold,
                )
                Text(
                    text = if (kind == WidgetKind.SINGLE_ACTION) {
                        "Minimum grid size: 1x1 • Single quick action"
                    } else {
                        "Minimum grid size: 2x2 • Select up to ${WidgetCustomization.MAX_ACTIONS} actions"
                    },
                    style = MaterialTheme.typography.bodySmall,
                    color = EditorMuted,
                )
            }
            TextButton(onClick = { draft = WidgetCustomization.defaultFor(kind) }) {
                Text("Reset", color = EditorAccent)
            }
        }

        WidgetLivePreview(config = draft, kind = kind)

        if (kind == WidgetKind.SINGLE_ACTION) {
            val selectedAction = draft.actions.firstOrNull() ?: ShortcutActions.ACTION_NEW_NOTE
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(EditorSurface, RoundedCornerShape(10.dp))
                    .border(1.dp, EditorBorder, RoundedCornerShape(10.dp))
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text("Choose Quick Action", color = EditorText, fontWeight = FontWeight.SemiBold)
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    WidgetActionCatalog.ALL.forEach { opt ->
                        val active = selectedAction == opt.action
                        OutlinedButton(
                            onClick = { draft = draft.copy(actions = listOf(opt.action)) },
                            colors = if (active) {
                                ButtonDefaults.outlinedButtonColors(
                                    containerColor = EditorAccent,
                                    contentColor = EditorContrast,
                                )
                            } else {
                                ButtonDefaults.outlinedButtonColors(contentColor = EditorText)
                            },
                        ) {
                            Text(opt.label)
                        }
                    }
                }
            }
        } else {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(EditorSurface, RoundedCornerShape(10.dp))
                .border(1.dp, EditorBorder, RoundedCornerShape(10.dp))
                .padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Text("Shown Actions (${draft.actions.size}/${WidgetCustomization.MAX_ACTIONS})", color = EditorText, fontWeight = FontWeight.SemiBold)
            Text(
                text = "Reorder or remove actions shown inside the widget area:",
                color = EditorMuted,
                style = MaterialTheme.typography.bodySmall,
            )

            draft.actions.forEachIndexed { index, action ->
                val option = WidgetActionCatalog.optionFor(action)
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(EditorBg, RoundedCornerShape(8.dp))
                        .border(1.dp, EditorBorder, RoundedCornerShape(8.dp))
                        .padding(horizontal = 10.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Image(
                        painter = painterResource(drawableForAction(action)),
                        contentDescription = null,
                        colorFilter = ColorFilter.tint(if (index == 0 && draft.highlightFirstAction) EditorAccent else EditorText),
                        modifier = Modifier.size(18.dp),
                    )
                    Text(
                        text = option?.label ?: action,
                        color = EditorText,
                        style = MaterialTheme.typography.bodyMedium,
                        fontWeight = FontWeight.Medium,
                        modifier = Modifier.weight(1f),
                    )
                    OutlinedButton(
                        enabled = index > 0,
                        onClick = {
                            val next = draft.actions.toMutableList()
                            val prev = next[index - 1]
                            next[index - 1] = next[index]
                            next[index] = prev
                            draft = draft.copy(actions = next)
                        },
                    ) {
                        Text("Up")
                    }
                    OutlinedButton(
                        enabled = index < draft.actions.lastIndex,
                        onClick = {
                            val next = draft.actions.toMutableList()
                            val after = next[index + 1]
                            next[index + 1] = next[index]
                            next[index] = after
                            draft = draft.copy(actions = next)
                        },
                    ) {
                        Text("Dn")
                    }
                    TextButton(
                        enabled = draft.actions.size > 1,
                        onClick = {
                            if (draft.actions.size > 1) {
                                draft = draft.copy(actions = draft.actions.filterNot { it == action })
                            }
                        },
                    ) {
                        Text("Remove", color = Color(0xFFDC8A82))
                    }
                }
            }

            val availableToAdd = WidgetActionCatalog.ALL.filter { opt -> opt.action !in draft.actions }
            if (availableToAdd.isNotEmpty() && draft.actions.size < WidgetCustomization.MAX_ACTIONS) {
                Text(
                    text = "Add to widget:",
                    color = EditorMuted,
                    style = MaterialTheme.typography.labelMedium,
                )
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    availableToAdd.forEach { opt ->
                        OutlinedButton(
                            onClick = {
                                if (draft.actions.size < WidgetCustomization.MAX_ACTIONS) {
                                    draft = draft.copy(actions = draft.actions + opt.action)
                                }
                            },
                        ) {
                            Text("+ ${opt.label}", color = EditorAccent)
                        }
                    }
                }
            }
        }
        }

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .background(EditorSurface, RoundedCornerShape(10.dp))
                .border(1.dp, EditorBorder, RoundedCornerShape(10.dp))
                .padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Text("Widget Appearance & Content", color = EditorText, fontWeight = FontWeight.SemiBold)
            if (kind != WidgetKind.SINGLE_ACTION) {
                OutlinedTextField(
                    value = draft.title,
                    onValueChange = { draft = draft.copy(title = it.take(28)) },
                    label = { Text("Widget Title") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                OutlinedTextField(
                    value = draft.subtitle,
                    onValueChange = { draft = draft.copy(subtitle = it.take(32)) },
                    label = { Text("Subtitle (shown below title when enabled)") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )

                WidgetToggleRow("Show Header Bar", draft.showHeader) {
                    draft = draft.copy(showHeader = it)
                }
                if (draft.showHeader) {
                    WidgetToggleRow("Show Subtitle", draft.showSubtitle) {
                        draft = draft.copy(showSubtitle = it)
                    }
                    WidgetToggleRow("Show Customize Icon on Widget", draft.showCustomizeButton) {
                        draft = draft.copy(showCustomizeButton = it)
                    }
                }
            }
            WidgetToggleRow("Show Action Labels", draft.showLabels) {
                draft = draft.copy(showLabels = it)
            }
            WidgetToggleRow(
                when {
                    kind == WidgetKind.SINGLE_ACTION && draft.themeStyle == WidgetThemeStyle.TRANSPARENT ->
                        "Use Sage Accent Icon"
                    kind == WidgetKind.SINGLE_ACTION ->
                        "Accent Icon Badge"
                    else ->
                        "Highlight First Action"
                },
                draft.highlightFirstAction,
            ) {
                draft = draft.copy(highlightFirstAction = it)
            }

            if (kind != WidgetKind.SINGLE_ACTION) {
                Text("Layout Style", color = EditorAccent, style = MaterialTheme.typography.labelLarge)
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    WidgetLayoutStyle.entries.forEach { style ->
                        val selected = draft.layoutStyle == style
                        OutlinedButton(
                            onClick = { draft = draft.copy(layoutStyle = style) },
                            colors = if (selected) {
                                ButtonDefaults.outlinedButtonColors(
                                    containerColor = EditorAccent,
                                    contentColor = EditorContrast,
                                )
                            } else {
                                ButtonDefaults.outlinedButtonColors(contentColor = EditorText)
                            },
                        ) {
                            Text(style.label)
                        }
                    }
                }
            }

            Text("Widget Theme", color = EditorAccent, style = MaterialTheme.typography.labelLarge)
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                WidgetThemeStyle.entries.forEach { theme ->
                    val selected = draft.themeStyle == theme
                    OutlinedButton(
                        onClick = { draft = draft.copy(themeStyle = theme) },
                        colors = if (selected) {
                            ButtonDefaults.outlinedButtonColors(
                                containerColor = EditorAccent,
                                contentColor = EditorContrast,
                            )
                        } else {
                            ButtonDefaults.outlinedButtonColors(contentColor = EditorText)
                        },
                    ) {
                        Text(theme.label)
                    }
                }
            }
        }

        Button(
            onClick = { onSave(draft.normalized()) },
            colors = ButtonDefaults.buttonColors(
                containerColor = EditorAccent,
                contentColor = EditorContrast,
            ),
            modifier = Modifier.fillMaxWidth(),
        ) {
            Text("Apply Widget Settings")
        }

        OutlinedButton(
            onClick = onCancel,
            modifier = Modifier.fillMaxWidth(),
        ) {
            Text("Cancel", color = EditorText)
        }
    }
}

@Composable
private fun WidgetToggleRow(
    label: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable { onCheckedChange(!checked) }
            .padding(vertical = 2.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, color = EditorText, style = MaterialTheme.typography.bodyMedium)
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}
