package agency.oneorigin.intouch.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import agency.oneorigin.intouch.BuildConfig
import agency.oneorigin.intouch.initialsOf
import agency.oneorigin.intouch.ui.theme.LocalInTouchColors

private enum class GateMode { Unlock, Create }

@Composable
fun GateScreen(
    busy: Boolean,
    hasVault: Boolean,
    knownName: String?,
    knownHandle: String?,
    quickUnlockReady: Boolean,
    quickUnlockSupported: Boolean,
    quickUnlockError: String?,
    onCreate: (String, String, String, String) -> Unit,
    onUnlock: (String) -> Unit,
    onQuickUnlock: () -> Unit,
    onReset: () -> Unit,
) {
    var mode by rememberSaveable(hasVault) {
        mutableStateOf(if (hasVault) GateMode.Unlock else GateMode.Create)
    }
    var handle by rememberSaveable { mutableStateOf("") }
    var displayName by rememberSaveable { mutableStateOf("") }
    var passphrase by rememberSaveable { mutableStateOf("") }
    var confirmation by rememberSaveable { mutableStateOf("") }
    var relay by rememberSaveable { mutableStateOf("") }
    var advanced by rememberSaveable { mutableStateOf(false) }
    var revealed by rememberSaveable { mutableStateOf(false) }
    var usePassphrase by rememberSaveable(hasVault, quickUnlockReady) {
        mutableStateOf(!quickUnlockReady || !hasVault)
    }
    var autoTried by rememberSaveable { mutableStateOf(false) }
    var confirmReset by rememberSaveable { mutableStateOf(false) }
    val focusManager = LocalFocusManager.current

    val handleClean = handle.trim().removePrefix("@")
    val handleValid = handleClean.matches(Regex("[A-Za-z0-9._-]{2,32}"))
    val nameValid = displayName.trim().length >= 1
    val passValid = passphrase.length >= 8
    val confirmValid = confirmation == passphrase
    val canSubmit = when (mode) {
        GateMode.Unlock -> passphrase.length >= 8 && !busy
        GateMode.Create -> handleValid && nameValid && passValid && confirmValid && !busy
    }

    val submit = {
        focusManager.clearFocus()
        when (mode) {
            GateMode.Unlock -> if (canSubmit) onUnlock(passphrase)
            GateMode.Create -> if (canSubmit) {
                onCreate(handleClean, displayName.trim(), passphrase, relay.trim())
            }
        }
    }

    LaunchedEffect(hasVault, quickUnlockReady, mode) {
        if (hasVault && quickUnlockReady && !usePassphrase && !autoTried && mode == GateMode.Unlock) {
            autoTried = true
            onQuickUnlock()
        }
    }

    val greeting = knownName?.trim()?.takeIf { it.isNotBlank() }
    val handleLabel = knownHandle?.trim()?.takeIf { it.isNotBlank() }
    val firstName = greeting?.substringBefore(" ")?.takeIf { it.isNotBlank() }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(
                Brush.verticalGradient(
                    0f to MaterialTheme.colorScheme.background,
                    0.55f to MaterialTheme.colorScheme.background,
                    1f to MaterialTheme.colorScheme.surfaceContainerLow,
                ),
            ),
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .windowInsetsPadding(WindowInsets.safeDrawing)
                .imePadding()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 24.dp),
        ) {
            Spacer(Modifier.height(40.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                BrandMark(size = 44.dp)
                Spacer(Modifier.width(14.dp))
                Column {
                    Text(
                        text = "InTouch",
                        style = MaterialTheme.typography.titleLarge,
                        letterSpacing = (-0.6).sp,
                    )
                    Text(
                        text = "connect. communicate. collaborate. coordinate.",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }

            when {
                hasVault && mode == GateMode.Unlock -> {
                    Spacer(Modifier.height(44.dp))
                    if (!usePassphrase && quickUnlockReady) {
                        UnlockHero(
                            greeting = greeting,
                            handle = handleLabel,
                            busy = busy,
                            error = quickUnlockError,
                            onUnlock = onQuickUnlock,
                            onPassphrase = { usePassphrase = true },
                        )
                    } else {
                        PassphraseUnlock(
                            greeting = greeting,
                            handle = handleLabel,
                            passphrase = passphrase,
                            onPassphraseChange = { passphrase = it },
                            revealed = revealed,
                            onReveal = { revealed = !revealed },
                            busy = busy,
                            canSubmit = canSubmit,
                            error = quickUnlockError,
                            quickUnlockReady = quickUnlockReady,
                            onBiometric = {
                                usePassphrase = false
                                onQuickUnlock()
                            },
                            onSubmit = submit,
                            onReset = { confirmReset = true },
                        )
                    }
                }

                else -> {
                    Spacer(Modifier.height(34.dp))
                    Text(
                        text = "Create your identity.",
                        style = MaterialTheme.typography.displaySmall,
                        letterSpacing = (-1).sp,
                    )
                    Spacer(Modifier.height(10.dp))
                    Text(
                        text = "No email. No phone number. Nothing leaves this device until it is sealed for delivery.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.fillMaxWidth(0.94f),
                    )
                    Spacer(Modifier.height(24.dp))

                    GateField(
                        value = handle,
                        onValueChange = { handle = it.take(40) },
                        label = "Handle",
                        placeholder = "ada",
                        prefix = "@",
                        isError = handle.isNotEmpty() && !handleValid,
                        supporting = if (handle.isNotEmpty() && !handleValid) {
                            "2–32 letters, numbers, dots, dashes or underscores."
                        } else {
                            "How people recognise you. Your keys do the proving."
                        },
                        imeAction = ImeAction.Next,
                    )
                    Spacer(Modifier.height(14.dp))
                    GateField(
                        value = displayName,
                        onValueChange = { displayName = it.take(48) },
                        label = "Display name",
                        placeholder = "Ada Lovelace",
                        imeAction = ImeAction.Next,
                    )
                    Spacer(Modifier.height(14.dp))
                    GateField(
                        value = passphrase,
                        onValueChange = { passphrase = it },
                        label = "Vault passphrase",
                        placeholder = "At least 8 characters",
                        isError = passphrase.isNotEmpty() && !passValid,
                        supporting = when {
                            passphrase.isEmpty() -> "Protects your local database with Argon2id + SQLCipher."
                            !passValid -> "Use at least 8 characters."
                            passphrase.length < 12 -> "Usable — a longer phrase is stronger."
                            else -> "Strong passphrase."
                        },
                        keyboardType = KeyboardType.Password,
                        visualTransformation = if (revealed) {
                            VisualTransformation.None
                        } else {
                            PasswordVisualTransformation()
                        },
                        trailing = {
                            RevealButton(revealed) { revealed = !revealed }
                        },
                        imeAction = ImeAction.Next,
                    )
                    Spacer(Modifier.height(14.dp))
                    GateField(
                        value = confirmation,
                        onValueChange = { confirmation = it },
                        label = "Confirm passphrase",
                        placeholder = "Repeat it once",
                        isError = confirmation.isNotEmpty() && !confirmValid,
                        supporting = if (confirmation.isNotEmpty() && !confirmValid) {
                            "The two passphrases do not match."
                        } else {
                            null
                        },
                        keyboardType = KeyboardType.Password,
                        visualTransformation = if (revealed) {
                            VisualTransformation.None
                        } else {
                            PasswordVisualTransformation()
                        },
                        imeAction = ImeAction.Done,
                        onDone = submit,
                    )

                    Spacer(Modifier.height(4.dp))
                    TextButton(
                        onClick = { advanced = !advanced },
                        shape = RoundedCornerShape(12.dp),
                    ) {
                        Text(
                            text = if (advanced) "Hide relay settings" else "Relay settings",
                            style = MaterialTheme.typography.labelMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    AnimatedVisibility(visible = advanced) {
                        Column {
                            GateField(
                                value = relay,
                                onValueChange = { relay = it },
                                label = "Relay URL (optional)",
                                placeholder = "http://127.0.0.1:8788",
                                supporting = "Store-and-forward server for messages when you are offline.",
                                keyboardType = KeyboardType.Uri,
                                imeAction = ImeAction.Done,
                                onDone = submit,
                            )
                            Spacer(Modifier.height(8.dp))
                        }
                    }

                    Spacer(Modifier.height(18.dp))
                    PrimaryAction(
                        text = "Create identity",
                        loading = busy,
                        enabled = canSubmit,
                        onClick = submit,
                    )
                    if (quickUnlockSupported) {
                        Spacer(Modifier.height(12.dp))
                        LockNote("Next: unlock with your fingerprint or face.")
                    }
                }
            }

            Spacer(Modifier.height(24.dp))
            Surface(
                color = MaterialTheme.colorScheme.surfaceContainerLow,
                shape = RoundedCornerShape(20.dp),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Column(Modifier.padding(16.dp)) {
                    LockNote("Private by default — sealed with XChaCha20-Poly1305.")
                    Spacer(Modifier.height(6.dp))
                    Text(
                        text = "Your keys never leave this device. The relay only ever sees ciphertext addressed to a public key.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }

            Spacer(Modifier.height(24.dp))
            Text(
                text = "InTouch v${BuildConfig.VERSION_NAME.removeSuffix("-debug")} · local-first",
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.7f),
                modifier = Modifier.fillMaxWidth(),
                textAlign = TextAlign.Center,
            )
            Spacer(Modifier.height(28.dp))
        }
    }

    if (confirmReset) {
        AlertDialog(
            onDismissRequest = { confirmReset = false },
            title = { Text("Erase this device?") },
            text = {
                Text(
                    "Your identity, messages and Spaces on this device will be deleted. " +
                        "There is no recovery without your passphrase.",
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        confirmReset = false
                        onReset()
                    },
                ) {
                    Text("Erase", color = MaterialTheme.colorScheme.error)
                }
            },
            dismissButton = {
                TextButton(onClick = { confirmReset = false }) { Text("Keep my vault") }
            },
        )
    }
}

@Composable
private fun UnlockHero(
    greeting: String?,
    handle: String?,
    busy: Boolean,
    error: String?,
    onUnlock: () -> Unit,
    onPassphrase: () -> Unit,
) {
    val initials = greeting?.let { initialsOf(it) } ?: "IT"
    Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.fillMaxWidth()) {
        Box(
            Modifier
                .size(96.dp)
                .border(1.5.dp, LocalInTouchColors.current.turquoise.copy(alpha = 0.55f), CircleShape)
                .padding(7.dp)
                .background(
                    Brush.linearGradient(
                        listOf(
                            MaterialTheme.colorScheme.surfaceContainerHigh,
                            MaterialTheme.colorScheme.surfaceContainer,
                        ),
                    ),
                    CircleShape,
                ),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = initials,
                style = MaterialTheme.typography.headlineMedium,
                color = LocalInTouchColors.current.turquoise,
                fontWeight = FontWeight.SemiBold,
            )
        }
        Spacer(Modifier.height(18.dp))
        Text(
            text = greeting?.let { "Welcome back, ${it.substringBefore(" ")}." } ?: "Welcome back.",
            style = MaterialTheme.typography.headlineSmall,
            textAlign = TextAlign.Center,
        )
        if (handle != null) {
            Spacer(Modifier.height(4.dp))
            Text(
                text = handle,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        Spacer(Modifier.height(28.dp))

        Surface(
            onClick = onUnlock,
            enabled = !busy,
            color = MaterialTheme.colorScheme.primary,
            contentColor = MaterialTheme.colorScheme.onPrimary,
            shape = RoundedCornerShape(24.dp),
            modifier = Modifier.fillMaxWidth(),
        ) {
            Row(
                modifier = Modifier.padding(horizontal = 22.dp, vertical = 20.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                FingerprintMark(
                    color = MaterialTheme.colorScheme.onPrimary,
                    modifier = Modifier.size(34.dp),
                )
                Spacer(Modifier.width(16.dp))
                Column(Modifier.weight(1f)) {
                    Text(
                        text = if (busy) "Unlocking…" else "Unlock",
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                    )
                    Text(
                        text = "Fingerprint or face",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onPrimary.copy(alpha = 0.72f),
                    )
                }
                if (!busy) {
                    Text(
                        text = "→",
                        style = MaterialTheme.typography.titleLarge,
                        color = MaterialTheme.colorScheme.onPrimary.copy(alpha = 0.9f),
                    )
                }
            }
        }

        if (error != null) {
            Spacer(Modifier.height(14.dp))
            Text(
                text = error,
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.error,
                textAlign = TextAlign.Center,
            )
        }

        Spacer(Modifier.height(14.dp))
        TextButton(onClick = onPassphrase, shape = CircleShape) {
            Text(
                "Use passphrase instead",
                style = MaterialTheme.typography.labelLarge,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        Spacer(Modifier.height(2.dp))
        LockNote("One touch. Your passphrase stays the only recovery.")
    }
}

@Composable
private fun PassphraseUnlock(
    greeting: String?,
    handle: String?,
    passphrase: String,
    onPassphraseChange: (String) -> Unit,
    revealed: Boolean,
    onReveal: () -> Unit,
    busy: Boolean,
    canSubmit: Boolean,
    error: String?,
    quickUnlockReady: Boolean,
    onBiometric: () -> Unit,
    onSubmit: () -> Unit,
    onReset: () -> Unit,
) {
    Column(Modifier.fillMaxWidth()) {
        Text(
            text = greeting?.let { "Welcome back, ${it.substringBefore(" ")}." } ?: "Welcome back.",
            style = MaterialTheme.typography.displaySmall,
            letterSpacing = (-1).sp,
        )
        Spacer(Modifier.height(8.dp))
        Text(
            text = handle?.let { "$it · your vault is sealed on this device." }
                ?: "Unlock your vault to continue. Everything stays on this device until it is sealed for delivery.",
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Spacer(Modifier.height(24.dp))

        GateField(
            value = passphrase,
            onValueChange = onPassphraseChange,
            label = "Vault passphrase",
            placeholder = "Your passphrase",
            isError = error != null,
            supporting = error,
            keyboardType = KeyboardType.Password,
            visualTransformation = if (revealed) {
                VisualTransformation.None
            } else {
                PasswordVisualTransformation()
            },
            trailing = { RevealButton(revealed, onReveal) },
            imeAction = ImeAction.Done,
            onDone = onSubmit,
        )
        Spacer(Modifier.height(18.dp))
        PrimaryAction(
            text = "Unlock vault",
            loading = busy,
            enabled = canSubmit,
            onClick = onSubmit,
        )
        if (quickUnlockReady) {
            Spacer(Modifier.height(8.dp))
            TextButton(onClick = onBiometric, shape = CircleShape) {
                FingerprintMark(
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.size(16.dp),
                )
                Spacer(Modifier.width(8.dp))
                Text(
                    "Unlock with fingerprint or face",
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
        Spacer(Modifier.height(10.dp))
        TextButton(onClick = onReset, shape = CircleShape) {
            Text(
                "Erase this device",
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.75f),
            )
        }
    }
}

@Composable
private fun RevealButton(revealed: Boolean, onToggle: () -> Unit) {
    IconButton(onClick = onToggle) {
        Icon(
            imageVector = if (revealed) InTouchIcons.VisibilityOff else InTouchIcons.Visibility,
            contentDescription = if (revealed) "Hide passphrase" else "Show passphrase",
            tint = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

@Composable
private fun FingerprintMark(
    color: androidx.compose.ui.graphics.Color,
    modifier: Modifier = Modifier,
) {
    Canvas(modifier) {
        val stroke = size.minDimension * 0.08f
        val center = Offset(size.width / 2f, size.height * 0.56f)
        val radii = listOf(0.14f, 0.26f, 0.38f)
        radii.forEachIndexed { index, fraction ->
            val radius = size.minDimension * fraction
            drawArc(
                color = color.copy(alpha = if (index == 0) 0.95f else 0.75f),
                startAngle = 200f + index * 4f,
                sweepAngle = 140f + index * 2f,
                useCenter = false,
                topLeft = Offset(center.x - radius, center.y - radius),
                size = Size(radius * 2, radius * 2),
                style = Stroke(width = stroke, cap = StrokeCap.Round),
            )
        }
        drawArc(
            color = color.copy(alpha = 0.55f),
            startAngle = 220f,
            sweepAngle = 100f,
            useCenter = false,
            topLeft = Offset(
                center.x - size.minDimension * 0.48f,
                center.y - size.minDimension * 0.48f,
            ),
            size = Size(size.minDimension * 0.96f, size.minDimension * 0.96f),
            style = Stroke(width = stroke * 0.8f, cap = StrokeCap.Round),
        )
    }
}

@Composable
private fun GateField(
    value: String,
    onValueChange: (String) -> Unit,
    label: String,
    placeholder: String,
    modifier: Modifier = Modifier,
    prefix: String? = null,
    supporting: String? = null,
    isError: Boolean = false,
    keyboardType: KeyboardType = KeyboardType.Text,
    visualTransformation: VisualTransformation = VisualTransformation.None,
    trailing: (@Composable () -> Unit)? = null,
    imeAction: ImeAction = ImeAction.Next,
    onDone: () -> Unit = {},
) {
    val colors = LocalInTouchColors.current
    OutlinedTextField(
        value = value,
        onValueChange = onValueChange,
        label = { Text(label) },
        placeholder = {
            Text(
                text = placeholder,
                style = MaterialTheme.typography.bodyLarge,
                color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.55f),
            )
        },
        prefix = prefix?.let {
            {
                Text(
                    text = it,
                    style = MaterialTheme.typography.bodyLarge,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        },
        trailingIcon = trailing,
        supportingText = supporting?.let {
            {
                Text(
                    text = it,
                    style = MaterialTheme.typography.labelSmall,
                    color = if (isError) {
                        MaterialTheme.colorScheme.error
                    } else {
                        MaterialTheme.colorScheme.onSurfaceVariant
                    },
                )
            }
        },
        isError = isError,
        singleLine = true,
        shape = RoundedCornerShape(18.dp),
        textStyle = MaterialTheme.typography.bodyLarge,
        visualTransformation = visualTransformation,
        keyboardOptions = KeyboardOptions(keyboardType = keyboardType, imeAction = imeAction),
        keyboardActions = KeyboardActions(onDone = { onDone() }),
        colors = OutlinedTextFieldDefaults.colors(
            focusedContainerColor = MaterialTheme.colorScheme.surfaceContainerLow,
            unfocusedContainerColor = MaterialTheme.colorScheme.surfaceContainerLow,
            errorContainerColor = MaterialTheme.colorScheme.surfaceContainerLow,
            unfocusedBorderColor = colors.hairline,
            focusedBorderColor = MaterialTheme.colorScheme.primary,
            cursorColor = MaterialTheme.colorScheme.primary,
        ),
        modifier = modifier.fillMaxWidth(),
    )
}
