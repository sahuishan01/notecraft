package com.notecraft.app.security

enum class LockMode(val title: String, val description: String) {
    IMMEDIATE(
        title = "Every App Switch",
        description = "Lock immediately when switching to another app or home screen",
    ),
    AFTER_TIMEOUT(
        title = "After Delay",
        description = "Stay unlocked briefly, then require biometric after custom minutes",
    ),
    ON_PHONE_LOCK(
        title = "On Phone Lock",
        description = "Lock whenever the phone screen locks or restarts",
    ),
    ON_APP_RESTART(
        title = "On App / Phone Restart",
        description = "Stay unlocked across switches until NoteCraft closes or phone restarts",
    ),
    ON_PHONE_RESTART(
        title = "On Phone Restart Only",
        description = "Stay unlocked until the phone reboots or you tap Lock",
    ),
}

data class LockSessionState(
    val unlocked: Boolean = false,
    val backgroundedElapsedMs: Long = -1L,
    val bootCount: Int = -1,
    val screenLockedDuringBackground: Boolean = false,
)

object LockPolicy {

    fun clampTimeoutMinutes(minutes: Int): Int = minutes.coerceIn(1, 1440)

    fun shouldLockOnResume(
        config: VaultConfig,
        session: LockSessionState,
        nowElapsedMs: Long,
        currentBootCount: Int,
        sameProcessUnlocked: Boolean,
        deviceCurrentlyLocked: Boolean,
    ): Boolean {
        if (!config.requireBiometric) return false
        if (!session.unlocked) return true

        // Device reboot detection via monotonic elapsed time or OS boot counter
        if (currentBootCount >= 0 && session.bootCount >= 0 && currentBootCount != session.bootCount) {
            return true
        }
        if (session.backgroundedElapsedMs > 0L && nowElapsedMs < session.backgroundedElapsedMs) {
            return true
        }

        return when (config.lockMode) {
            LockMode.IMMEDIATE -> true
            LockMode.AFTER_TIMEOUT -> {
                if (session.backgroundedElapsedMs <= 0L) {
                    !sameProcessUnlocked
                } else {
                    val elapsedAway = nowElapsedMs - session.backgroundedElapsedMs
                    val limitMs = clampTimeoutMinutes(config.lockTimeoutMinutes) * 60_000L
                    elapsedAway >= limitMs
                }
            }
            LockMode.ON_PHONE_LOCK -> session.screenLockedDuringBackground || deviceCurrentlyLocked
            LockMode.ON_APP_RESTART -> !sameProcessUnlocked
            LockMode.ON_PHONE_RESTART -> false
        }
    }
}
