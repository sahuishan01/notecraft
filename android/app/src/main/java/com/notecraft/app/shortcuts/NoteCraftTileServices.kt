package com.notecraft.app.shortcuts

import android.annotation.SuppressLint
import android.app.PendingIntent
import android.content.Intent
import android.os.Build
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService

abstract class BaseShortcutTileService(
    private val shortcutAction: String,
    private val tileSubtitle: String,
) : TileService() {

    override fun onStartListening() {
        super.onStartListening()
        qsTile?.let { tile ->
            tile.state = Tile.STATE_INACTIVE
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                tile.subtitle = tileSubtitle
            }
            tile.updateTile()
        }
    }

    override fun onClick() {
        super.onClick()
        val intent = ShortcutActions.buildLaunchIntent(this, shortcutAction)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            val pendingIntent = PendingIntent.getActivity(
                this,
                ShortcutActions.requestCodeFor(shortcutAction) + 200,
                intent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
            )
            startActivityAndCollapse(pendingIntent)
        } else {
            startLegacyTileActivity(intent)
        }
    }

    @Suppress("DEPRECATION")
    @SuppressLint("StartActivityAndCollapseDeprecated")
    private fun startLegacyTileActivity(intent: Intent) {
        startActivityAndCollapse(intent)
    }
}

class QuickNoteTileService : BaseShortcutTileService(
    shortcutAction = ShortcutActions.ACTION_NEW_NOTE,
    tileSubtitle = "New Note",
)

class DailyNoteTileService : BaseShortcutTileService(
    shortcutAction = ShortcutActions.ACTION_DAILY_NOTE,
    tileSubtitle = "Today",
)

class SearchNoteTileService : BaseShortcutTileService(
    shortcutAction = ShortcutActions.ACTION_SEARCH,
    tileSubtitle = "Search",
)
