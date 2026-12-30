package com.saucefourmi.ultimaterustcleaner

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.Image
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.CleaningServices
import androidx.compose.material.icons.filled.DarkMode
import androidx.compose.material.icons.filled.DeleteOutline
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.LightMode
import androidx.compose.material.icons.filled.PhotoLibrary
import androidx.compose.material.icons.filled.PieChart
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import com.saucefourmi.ultimaterustcleaner.ui.components.ActionConfirmationSheet
import com.saucefourmi.ultimaterustcleaner.ui.components.BusyProgressBanner
import com.saucefourmi.ultimaterustcleaner.ui.components.FolderPickerSheet
import com.saucefourmi.ultimaterustcleaner.ui.components.RiskExplanationSheet
import com.saucefourmi.ultimaterustcleaner.ui.screens.CleanHubScreen
import com.saucefourmi.ultimaterustcleaner.ui.screens.DashboardScreen
import com.saucefourmi.ultimaterustcleaner.ui.screens.FilesHubScreen
import com.saucefourmi.ultimaterustcleaner.ui.screens.FullScreenPhotoDialog
import com.saucefourmi.ultimaterustcleaner.ui.screens.MediaHubScreen
import com.saucefourmi.ultimaterustcleaner.ui.screens.PermissionGateScreen
import com.saucefourmi.ultimaterustcleaner.ui.screens.SettingsScreen
import com.saucefourmi.ultimaterustcleaner.ui.screens.TrashScreen
import com.saucefourmi.ultimaterustcleaner.ui.theme.ClaudeDarkPalette
import com.saucefourmi.ultimaterustcleaner.ui.theme.LocalCleanerPalette
import com.saucefourmi.ultimaterustcleaner.ui.theme.ParcheminLightPalette
import com.saucefourmi.ultimaterustcleaner.ui.theme.UltimateCleanerTheme
import com.saucefourmi.ultimaterustcleaner.viewmodel.BottomNavTab
import com.saucefourmi.ultimaterustcleaner.viewmodel.CleanerViewModel
import com.saucefourmi.ultimaterustcleaner.viewmodel.FolderPickerTarget
import uniffi.cleaner_android_ffi.FfiActionKind
import uniffi.cleaner_android_ffi.FfiThemeMode

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            val viewModel: CleanerViewModel = viewModel()
            val state by viewModel.uiState.collectAsStateWithLifecycle()

            val systemDark = isSystemInDarkTheme()
            val darkTheme = when (state.config?.theme) {
                FfiThemeMode.LIGHT -> false
                FfiThemeMode.DARK -> true
                FfiThemeMode.SYSTEM -> systemDark
                null -> true
            }

            LaunchedEffect(darkTheme) {
                val bg = (if (darkTheme) ClaudeDarkPalette.bg else ParcheminLightPalette.bg).toArgb()
                enableEdgeToEdge(
                    statusBarStyle = if (darkTheme) {
                        SystemBarStyle.dark(bg)
                    } else {
                        SystemBarStyle.light(bg, bg)
                    },
                    navigationBarStyle = if (darkTheme) {
                        SystemBarStyle.dark(bg)
                    } else {
                        SystemBarStyle.light(bg, bg)
                    },
                )
            }

            // Revérifie automatiquement la permission au retour des Paramètres Android.
            val lifecycleOwner = LocalLifecycleOwner.current
            DisposableEffect(lifecycleOwner) {
                val observer = LifecycleEventObserver { _, event ->
                    if (event == Lifecycle.Event.ON_RESUME) {
                        viewModel.refreshPermissionAndStorage()
                    }
                }
                lifecycleOwner.lifecycle.addObserver(observer)
                onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
            }

            UltimateCleanerTheme(darkTheme = darkTheme) {
                CleanerAppRoot(
                    viewModel = viewModel,
                    darkTheme = darkTheme,
                )
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun CleanerAppRoot(
    viewModel: CleanerViewModel,
    darkTheme: Boolean,
) {
    val state by viewModel.uiState.collectAsStateWithLifecycle()
    val palette = LocalCleanerPalette.current
    val snackbarHostState = remember { SnackbarHostState() }

    LaunchedEffect(state.snackbarMessage) {
        val msg = state.snackbarMessage
        if (!msg.isNullOrBlank()) {
            snackbarHostState.showSnackbar(msg)
            viewModel.clearSnackbar()
        }
    }

    if (!state.hasStoragePermission) {
        Scaffold(
            containerColor = palette.bg,
            snackbarHost = { SnackbarHost(snackbarHostState) },
        ) { innerPadding ->
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(innerPadding),
            ) {
                PermissionGateScreen(
                    onRefreshPermission = { viewModel.refreshPermissionAndStorage() },
                )
            }
        }
        return
    }

    Scaffold(
        containerColor = palette.bg,
        snackbarHost = { SnackbarHost(snackbarHostState) },
        topBar = {
            if (!state.showTrashScreen) {
                TopAppBar(
                    colors = TopAppBarDefaults.topAppBarColors(
                        containerColor = palette.bg,
                        titleContentColor = palette.textStrong,
                    ),
                    title = {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Image(
                                painter = painterResource(id = R.drawable.app_logo),
                                contentDescription = null,
                                modifier = Modifier.size(26.dp),
                            )
                            Spacer(modifier = Modifier.width(8.dp))
                            Text(
                                text = "UltimateRustCleaner",
                                style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.Bold),
                                color = palette.textStrong,
                            )
                        }
                    },
                    actions = {
                        IconButton(
                            onClick = { viewModel.openTrashScreen() },
                            enabled = !state.isBusy,
                        ) {
                            BadgedBox(
                                badge = {
                                    if (state.trashItems.isNotEmpty()) {
                                        Badge(
                                            containerColor = palette.accent,
                                            contentColor = palette.onAccent,
                                        ) {
                                            Text(
                                                text = if (state.trashItems.size > 99) "99+" else "${state.trashItems.size}",
                                                fontSize = 10.sp,
                                            )
                                        }
                                    }
                                },
                            ) {
                                Icon(
                                    imageVector = Icons.Default.DeleteOutline,
                                    contentDescription = "Corbeille locale",
                                    tint = palette.text,
                                )
                            }
                        }
                        IconButton(
                            onClick = {
                                val next = if (darkTheme) FfiThemeMode.LIGHT else FfiThemeMode.DARK
                                viewModel.setTheme(next)
                            },
                        ) {
                            Icon(
                                imageVector = if (darkTheme) Icons.Default.LightMode else Icons.Default.DarkMode,
                                contentDescription = "Changer le thème",
                                tint = palette.accentSoft,
                            )
                        }
                    },
                )
            }
        },
        bottomBar = {
            if (!state.showTrashScreen) {
                NavigationBar(
                    containerColor = palette.surface,
                    contentColor = palette.text,
                ) {
                    val navItems = listOf(
                        Triple(BottomNavTab.HOME, "Accueil", Icons.Default.Home),
                        Triple(BottomNavTab.CLEAN, "Nettoyer", Icons.Default.CleaningServices),
                        Triple(BottomNavTab.MEDIA, "Médias", Icons.Default.PhotoLibrary),
                        Triple(BottomNavTab.FILES, "Disque", Icons.Default.PieChart),
                        Triple(BottomNavTab.SETTINGS, "Réglages", Icons.Default.Settings),
                    )
                    navItems.forEach { (tab, label, icon) ->
                        val selected = state.currentNav == tab
                        NavigationBarItem(
                            selected = selected,
                            onClick = { viewModel.selectBottomNav(tab) },
                            enabled = !state.isBusy,
                            icon = { Icon(icon, contentDescription = label) },
                            label = { Text(label, fontSize = 11.sp, maxLines = 1) },
                            colors = NavigationBarItemDefaults.colors(
                                selectedIconColor = palette.accent,
                                selectedTextColor = palette.accent,
                                indicatorColor = palette.selectionBg,
                                unselectedIconColor = palette.muted,
                                unselectedTextColor = palette.muted,
                            ),
                        )
                    }
                }
            }
        },
    ) { innerPadding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding),
        ) {
            if (state.isBusy) {
                BusyProgressBanner(
                    stage = state.progressStage,
                    scanned = state.progressScanned,
                    fraction = state.progressFraction,
                    onCancel = { viewModel.cancelCurrentOperation() },
                )
            }

            Box(modifier = Modifier.weight(1f)) {
                if (state.showTrashScreen) {
                    TrashScreen(
                        state = state,
                        onBack = { viewModel.closeTrashScreen() },
                        onRestore = { viewModel.restoreTrashItem(it) },
                        onDeletePermanently = { viewModel.requestConfirmDeleteSingleTrashItem(it) },
                        onEmptyAll = { viewModel.requestConfirmAction(FfiActionKind.EMPTY_BIN) },
                    )
                } else {
                    when (state.currentNav) {
                        BottomNavTab.HOME -> DashboardScreen(
                            state = state,
                            onAnalyzeNow = { viewModel.runDashboardScan() },
                            onOpenTab = { viewModel.selectSubTab(it) },
                            onOpenTrash = { viewModel.openTrashScreen() },
                            onSnoozeReminder = { viewModel.snoozeReminder(3) },
                            onExplainRisk = { lvl, msg -> viewModel.showRiskExplanation(lvl, msg) },
                        )
                        BottomNavTab.CLEAN -> CleanHubScreen(
                            state = state,
                            onSelectSubTab = { viewModel.selectSubTab(it) },
                            onPickFolder = { viewModel.openFolderPicker(FolderPickerTarget.SCAN_FOLDER) },
                            onUpdateMinMb = { viewModel.updateScanParams(minMb = it) },
                            onUpdateDays = { viewModel.updateScanParams(days = it) },
                            onAnalyze = { viewModel.runActiveScan() },
                            onOpenTrash = { viewModel.openTrashScreen() },
                            onSearchChange = { viewModel.updateSearch(it) },
                            onFilterChange = { viewModel.updateFilterMode(it) },
                            onRiskFilterChange = { viewModel.updateRiskFilter(it) },
                            onSortFieldChange = { viewModel.updateSortField(it) },
                            onToggleSortDir = { viewModel.toggleSortDirection() },
                            onToggleItem = { viewModel.toggleItemChecked(it) },
                            onCheckSafeOnly = { viewModel.checkSafeOnly() },
                            onCheckAll = { viewModel.checkAll() },
                            onUncheckAll = { viewModel.uncheckAll() },
                            onTrashSelected = { viewModel.requestConfirmAction(FfiActionKind.TRASH) },
                            onExportCsv = { viewModel.exportCurrentResultsCsv() },
                            onOpenExternalFile = { viewModel.openFile(it) },
                            onExplainRisk = { lvl, msg -> viewModel.showRiskExplanation(lvl, msg) },
                        )
                        BottomNavTab.MEDIA -> MediaHubScreen(
                            state = state,
                            onSelectSubTab = { viewModel.selectSubTab(it) },
                            onPickFolder = { viewModel.openFolderPicker(FolderPickerTarget.SCAN_FOLDER) },
                            onUpdateSimilarityThreshold = { viewModel.updateScanParams(similarThreshold = it) },
                            onAnalyze = { viewModel.runActiveScan() },
                            onSearchChange = { viewModel.updateSearch(it) },
                            onFilterChange = { viewModel.updateFilterMode(it) },
                            onRiskFilterChange = { viewModel.updateRiskFilter(it) },
                            onSortFieldChange = { viewModel.updateSortField(it) },
                            onToggleSortDir = { viewModel.toggleSortDirection() },
                            onToggleItem = { viewModel.toggleItemChecked(it) },
                            onCheckSafeOnly = { viewModel.checkSafeOnly() },
                            onCheckAll = { viewModel.checkAll() },
                            onUncheckAll = { viewModel.uncheckAll() },
                            onTrashSelected = { viewModel.requestConfirmAction(FfiActionKind.TRASH) },
                            onExportCsv = { viewModel.exportCurrentResultsCsv() },
                            onOpenExternalFile = { viewModel.openFile(it) },
                            onPreviewPhoto = { viewModel.openPhotoPreview(it) },
                            onExplainRisk = { lvl, msg -> viewModel.showRiskExplanation(lvl, msg) },
                        )
                        BottomNavTab.FILES -> FilesHubScreen(
                            state = state,
                            onSelectSubTab = { viewModel.selectSubTab(it) },
                            onPickFolder = { viewModel.openFolderPicker(FolderPickerTarget.SCAN_FOLDER) },
                            onAnalyze = { viewModel.runActiveScan() },
                            onNavigateDiskFolder = { viewModel.navigateDiskFolder(it) },
                            onNavigateParent = { viewModel.navigateToParentFolder() },
                            onUpdateByMonth = { viewModel.updateScanParams(byMonth = it) },
                            onUpsertRule = { viewModel.upsertCustomRule(it) },
                            onDeleteRule = { viewModel.deleteCustomRule(it) },
                            onToggleRule = { id, en -> viewModel.toggleCustomRule(id, en) },
                            onApplyOrganize = { viewModel.requestConfirmAction(FfiActionKind.ORGANIZE) },
                            onUndoLastOrganize = { viewModel.undoLastOrganize() },
                            onSearchChange = { viewModel.updateSearch(it) },
                            onFilterChange = { viewModel.updateFilterMode(it) },
                            onRiskFilterChange = { viewModel.updateRiskFilter(it) },
                            onSortFieldChange = { viewModel.updateSortField(it) },
                            onToggleSortDir = { viewModel.toggleSortDirection() },
                            onToggleItem = { viewModel.toggleItemChecked(it) },
                            onCheckSafeOnly = { viewModel.checkSafeOnly() },
                            onCheckAll = { viewModel.checkAll() },
                            onUncheckAll = { viewModel.uncheckAll() },
                            onTrashSelected = { viewModel.requestConfirmAction(FfiActionKind.TRASH) },
                            onExportCsv = { viewModel.exportCurrentResultsCsv() },
                            onOpenExternalFile = { viewModel.openFile(it) },
                            onExplainRisk = { lvl, msg -> viewModel.showRiskExplanation(lvl, msg) },
                        )
                        BottomNavTab.SETTINGS -> SettingsScreen(
                            state = state,
                            onSetTheme = { viewModel.setTheme(it) },
                            onAddExcludedDir = { viewModel.openFolderPicker(FolderPickerTarget.EXCLUDED_DIR) },
                            onRemoveExcludedDir = { viewModel.removeExcludedDir(it) },
                            onSetReminder = { en, days -> viewModel.setReminder(en, days) },
                            onResetSnooze = { viewModel.resetReminderSnooze() },
                            onClearHistory = { viewModel.clearHistory() },
                            onOpenTrash = { viewModel.openTrashScreen() },
                        )
                    }
                }
            }
        }
    }

    // === Feuilles modales & aperçus globaux ===
    state.pendingConfirm?.let { pending ->
        ActionConfirmationSheet(
            pending = pending,
            storageRoot = state.storageRoot,
            trashCount = state.trashItems.size,
            trashTotalBytes = state.trashTotalBytes,
            onDismiss = { viewModel.dismissConfirmAction() },
            onConfirm = { viewModel.executeConfirmedAction() },
        )
    }

    state.folderPickerTarget?.let { target ->
        FolderPickerSheet(
            target = target,
            currentPath = state.folderPickerPath,
            storageRoot = state.storageRoot,
            subdirs = state.folderPickerSubdirs,
            onBrowse = { viewModel.browseFolderPicker(it) },
            onConfirm = { viewModel.confirmFolderPickerSelection(it) },
            onDismiss = { viewModel.dismissFolderPicker() },
        )
    }

    state.riskExplanation?.let { (level, reason) ->
        RiskExplanationSheet(
            level = level,
            reason = reason,
            onDismiss = { viewModel.dismissRiskExplanation() },
        )
    }

    state.photoPreviewItem?.let { photo ->
        FullScreenPhotoDialog(
            item = photo,
            storageRoot = state.storageRoot,
            onDismiss = { viewModel.dismissPhotoPreview() },
        )
    }
}
