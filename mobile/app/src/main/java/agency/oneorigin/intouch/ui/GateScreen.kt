package agency.oneorigin.intouch.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.safeDrawing
import agency.oneorigin.intouch.BuildConfig
import agency.oneorigin.intouch.ui.theme.LocalInTouchColors

private enum class GateMode { Unlock, Create }

@Composable
fun GateScreen(
    busy: Boolean,
    hasVault: Boolean,
    onCreate: (String, String, String, String) -> Unit,
    onUnlock: (String) -> Unit,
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
            Spacer(Modifier.height(56.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                BrandMark(size = 52.dp)
                Spacer(Modifier.width(16.dp))
                Column {
                    Text(
                        text = "InTouch",
                        style = MaterialTheme.typography.headlineLarge,
                        letterSpacing = (-1).sp,
                    )
                    Text(
                        text = "connect. communicate. collaborate. coordinate.",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }

            Spacer(Modifier.height(40.dp))
            Text(
                text = if (hasVault) "Welcome back." else "Your private space.",
                style = MaterialTheme.typography.displaySmall,
            )
            Spacer(Modifier.height(10.dp))
            Text(
                text = if (hasVault) {
                    "Unlock your vault to continue. Everything stays on this device until it is sealed for delivery."
                } else {
                    "Create an identity that belongs to you — no email, no phone number, no company in the middle."
                },
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.fillMaxWidth(0.92f),
            )

            Spacer(Modifier.height(28.dp))
            if (hasVault) {
                ModeToggle(mode) { mode = it }
                Spacer(Modifier.height(20.dp))
            }

            Column {
                AnimatedVisibility(
                    visible = mode == GateMode.Create,
                    enter = fadeIn() + slideInVertically(initialOffsetY = { it / 6 }),
                    exit = fadeOut() + slideOutVertically(targetOffsetY = { it / 6 }),
                ) {
                    Column {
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
                    }
                }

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
                        IconButton(onClick = { revealed = !revealed }) {
                            Icon(
                                imageVector = if (revealed) {
                                    InTouchIcons.VisibilityOff
                                } else {
                                    InTouchIcons.Visibility
                                },
                                contentDescription = if (revealed) "Hide passphrase" else "Show passphrase",
                                tint = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    },
                    imeAction = if (mode == GateMode.Create) ImeAction.Next else ImeAction.Done,
                    onDone = { if (mode == GateMode.Unlock) submit() },
                )

                AnimatedVisibility(
                    visible = mode == GateMode.Create,
                    enter = fadeIn() + slideInVertically(initialOffsetY = { it / 6 }),
                    exit = fadeOut(),
                ) {
                    Column {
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

                        Spacer(Modifier.height(6.dp))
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
                    }
                }
            }

            Spacer(Modifier.height(24.dp))
            PrimaryAction(
                text = if (mode == GateMode.Unlock) "Unlock vault" else "Create my identity",
                loading = busy,
                enabled = canSubmit,
                onClick = submit,
            )

            Spacer(Modifier.height(28.dp))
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

            Spacer(Modifier.height(28.dp))
            Text(
                text = "InTouch v${BuildConfig.VERSION_NAME.removeSuffix("-debug")} · local-first",
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.7f),
                modifier = Modifier.fillMaxWidth(),
                textAlign = TextAlign.Center,
            )
            Spacer(Modifier.height(32.dp))
        }
    }
}

@Composable
private fun ModeToggle(mode: GateMode, onSelect: (GateMode) -> Unit) {
    Surface(
        color = MaterialTheme.colorScheme.surfaceContainer,
        shape = CircleShape,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Row(Modifier.padding(4.dp)) {
            ToggleItem("Unlock", mode == GateMode.Unlock, Modifier.weight(1f)) {
                onSelect(GateMode.Unlock)
            }
            ToggleItem("Create", mode == GateMode.Create, Modifier.weight(1f)) {
                onSelect(GateMode.Create)
            }
        }
    }
}

@Composable
private fun ToggleItem(
    label: String,
    selected: Boolean,
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
) {
    Surface(
        onClick = onClick,
        shape = CircleShape,
        color = if (selected) {
            MaterialTheme.colorScheme.primary
        } else {
            MaterialTheme.colorScheme.surfaceContainer
        },
        contentColor = if (selected) {
            MaterialTheme.colorScheme.onPrimary
        } else {
            MaterialTheme.colorScheme.onSurfaceVariant
        },
        modifier = modifier.height(40.dp),
    ) {
        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            Text(
                text = label,
                style = MaterialTheme.typography.labelLarge,
                fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Medium,
            )
        }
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
