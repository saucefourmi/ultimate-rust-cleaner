package com.saucefourmi.ultimaterustcleaner.viewmodel

import android.app.Application
import android.os.SystemClock
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.saucefourmi.ultimaterustcleaner.platform.AndroidPlatform
import com.saucefourmi.ultimaterustcleaner.platform.ScanForegroundService
import com.saucefourmi.ultimaterustcleaner.platform.StorageVolumeStats
import com.saucefourmi.ultimaterustcleaner.ui.components.formatBytesUnsigned
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.cleaner_android_ffi.AndroidCleanerEngine
import uniffi.cleaner_android_ffi.CleanerException
import uniffi.cleaner_android_ffi.FfiActionKind
import uniffi.cleaner_android_ffi.FfiConfigSnapshot
import uniffi.cleaner_android_ffi.FfiCustomRule
import uniffi.cleaner_android_ffi.FfiDirectoryEntry
import uniffi.cleaner_android_ffi.FfiDiskInfo
import uniffi.cleaner_android_ffi.FfiItem
import uniffi.cleaner_android_ffi.FfiRiskLevel
import uniffi.cleaner_android_ffi.FfiSkippedEntry
import uniffi.cleaner_android_ffi.FfiTab
import uniffi.cleaner_android_ffi.FfiThemeMode
import uniffi.cleaner_android_ffi.FfiTrashedItem
import uniffi.cleaner_android_ffi.FfiDashboardSummary
import uniffi.cleaner_android_ffi.ScanProgressCallback
import java.io.File

enum class BottomNavTab(val label: String) {
    HOME("Accueil"),
    CLEAN("Nettoyer"),
    MEDIA("Médias"),
    FILES("Disque"),
    SETTINGS("Réglages"),
}

enum class ItemFilterMode(val label: String) {
    ALL("Tous"),
    CHECKED("Cochés"),
    UNCHECKED("Non cochés"),
}

enum class RiskFilterMode(val label: String) {
    ALL("Tous"),
    SAFE("Facile"),
    REVIEW("Moyen"),
    CAUTION("Dangereux"),
}

enum class ItemSortField(val label: String) {
    SIZE("Taille"),
    RISK("Risque"),
    NAME("Nom"),
    DATE("Date"),
}

enum class FolderPickerTarget {
    SCAN_FOLDER,
    EXCLUDED_DIR,
}

data class PendingActionConfirm(
    val action: FfiActionKind,
    val tab: FfiTab,
    val items: List<FfiItem>,
    val isIrreversible: Boolean,
    val singleTrashItemId: String? = null,
    val singleTrashItemName: String? = null,
)

data class CleanerUiState(
    val hasStoragePermission: Boolean = false,
    val currentNav: BottomNavTab = BottomNavTab.HOME,
    val cleanSubTab: FfiTab = FfiTab.CLEAN,
    val mediaSubTab: FfiTab = FfiTab.DUPLICATES,
    val filesSubTab: FfiTab = FfiTab.DISK,
    val showTrashScreen: Boolean = false,
    val storageRoot: String = "/storage/emulated/0",
    val currentFolder: String = "/storage/emulated/0",
    val config: FfiConfigSnapshot? = null,
    val dashboardSummary: FfiDashboardSummary? = null,
    val storageVolumes: List<StorageVolumeStats> = emptyList(),
    val items: List<FfiItem> = emptyList(),
    val skipped: List<FfiSkippedEntry> = emptyList(),
    val trashItems: List<FfiTrashedItem> = emptyList(),
    val searchQuery: String = "",
    val filterMode: ItemFilterMode = ItemFilterMode.ALL,
    val riskFilter: RiskFilterMode = RiskFilterMode.ALL,
    val sortField: ItemSortField = ItemSortField.SIZE,
    val sortDesc: Boolean = true,
    val isBusy: Boolean = false,
    val progressStage: String = "",
    val progressScanned: Long = 0L,
    val progressFraction: Float? = null,
    val statusMessage: String = "Prêt. Appuyez sur « Analyser ».",
    val snackbarMessage: String? = null,
    val pendingConfirm: PendingActionConfirm? = null,
    val folderPickerTarget: FolderPickerTarget? = null,
    val folderPickerPath: String = "/storage/emulated/0",
    val folderPickerSubdirs: List<FfiDirectoryEntry> = emptyList(),
    val riskExplanation: Pair<FfiRiskLevel, String>? = null,
    val photoPreviewItem: FfiItem? = null,
) {
    val activeScanTab: FfiTab
        get() = when (currentNav) {
            BottomNavTab.HOME -> FfiTab.DASHBOARD
            BottomNavTab.CLEAN -> cleanSubTab
            BottomNavTab.MEDIA -> mediaSubTab
            BottomNavTab.FILES -> filesSubTab
            BottomNavTab.SETTINGS -> FfiTab.SETTINGS
        }

    val selectedItems: List<FfiItem>
        get() = items.filter { it.checked }

    val selectedBytes: ULong
        get() = items.filter { it.checked }.fold(0UL) { acc, item -> acc + item.size }

    val trashTotalBytes: ULong
        get() = trashItems.fold(0UL) { acc, item -> acc + item.size }
}

class CleanerViewModel(application: Application) : AndroidViewModel(application) {

    private val appContext = application.applicationContext
    private val storageRootPath = AndroidPlatform.primaryStorageRoot().absolutePath
    private val configFilePath = File(appContext.filesDir, "config.json").absolutePath

    private val engine: AndroidCleanerEngine = AndroidCleanerEngine(
        configPath = configFilePath,
        storageRoot = storageRootPath,
    )

    private val _uiState = MutableStateFlow(
        CleanerUiState(
            hasStoragePermission = AndroidPlatform.hasFullStoragePermission(appContext),
            storageRoot = storageRootPath,
            currentFolder = storageRootPath,
            folderPickerPath = storageRootPath,
            storageVolumes = AndroidPlatform.listStorageVolumes(appContext),
        ),
    )
    val uiState: StateFlow<CleanerUiState> = _uiState.asStateFlow()

    init {
        ScanForegroundService.onCancelRequested = { cancelCurrentOperation() }
        refreshInitialState()
    }

    override fun onCleared() {
        ScanForegroundService.onCancelRequested = null
        ScanForegroundService.stop(appContext)
        engine.close()
        super.onCleared()
    }

    fun refreshPermissionAndStorage() {
        val granted = AndroidPlatform.hasFullStoragePermission(appContext)
        val volumes = AndroidPlatform.listStorageVolumes(appContext)
        _uiState.update {
            it.copy(
                hasStoragePermission = granted,
                storageVolumes = volumes,
            )
        }
        if (granted) {
            refreshTrash()
        }
    }

    private fun refreshInitialState() {
        viewModelScope.launch(Dispatchers.IO) {
            val cfg = engine.getConfig()
            val trash = if (AndroidPlatform.hasFullStoragePermission(appContext)) {
                engine.listTrash()
            } else {
                emptyList()
            }
            val savedFolder = cfg.lastFolder
                ?.takeIf { it.isNotBlank() && File(it).exists() && File(it).isDirectory }
                ?: storageRootPath
            _uiState.update {
                it.copy(
                    config = cfg,
                    currentFolder = savedFolder,
                    folderPickerPath = savedFolder,
                    trashItems = trash,
                    storageVolumes = AndroidPlatform.listStorageVolumes(appContext),
                )
            }
        }
    }

    fun clearSnackbar() {
        _uiState.update { it.copy(snackbarMessage = null) }
    }

    fun showRiskExplanation(level: FfiRiskLevel, reason: String) {
        _uiState.update { it.copy(riskExplanation = level to reason) }
    }

    fun dismissRiskExplanation() {
        _uiState.update { it.copy(riskExplanation = null) }
    }

    fun openPhotoPreview(item: FfiItem) {
        _uiState.update { it.copy(photoPreviewItem = item) }
    }

    fun dismissPhotoPreview() {
        _uiState.update { it.copy(photoPreviewItem = null) }
    }

    fun openTrashScreen() {
        _uiState.update { it.copy(showTrashScreen = true) }
        refreshTrash()
    }

    fun closeTrashScreen() {
        _uiState.update { it.copy(showTrashScreen = false) }
    }

    fun selectBottomNav(nav: BottomNavTab) {
        if (_uiState.value.isBusy) return
        val changed = _uiState.value.currentNav != nav || _uiState.value.showTrashScreen
        if (!changed) return
        _uiState.update {
            it.copy(
                currentNav = nav,
                showTrashScreen = false,
                items = emptyList(),
                skipped = emptyList(),
                searchQuery = "",
                filterMode = ItemFilterMode.ALL,
                riskFilter = RiskFilterMode.ALL,
                statusMessage = "Prêt.",
            )
        }
        if (nav == BottomNavTab.HOME) {
            refreshPermissionAndStorage()
        }
    }

    fun selectSubTab(tab: FfiTab) {
        if (_uiState.value.isBusy) return
        _uiState.update { state ->
            when (tab) {
                FfiTab.CLEAN, FfiTab.BIG, FfiTab.OLD, FfiTab.EMPTY -> state.copy(
                    currentNav = BottomNavTab.CLEAN,
                    cleanSubTab = tab,
                    showTrashScreen = false,
                    items = emptyList(),
                    skipped = emptyList(),
                    searchQuery = "",
                    filterMode = ItemFilterMode.ALL,
                    riskFilter = RiskFilterMode.ALL,
                    statusMessage = "Prêt.",
                )
                FfiTab.DUPLICATES, FfiTab.SIMILAR_PHOTOS -> state.copy(
                    currentNav = BottomNavTab.MEDIA,
                    mediaSubTab = tab,
                    showTrashScreen = false,
                    items = emptyList(),
                    skipped = emptyList(),
                    searchQuery = "",
                    filterMode = ItemFilterMode.ALL,
                    riskFilter = RiskFilterMode.ALL,
                    statusMessage = "Prêt.",
                )
                FfiTab.DISK, FfiTab.ORGANIZE -> state.copy(
                    currentNav = BottomNavTab.FILES,
                    filesSubTab = tab,
                    showTrashScreen = false,
                    items = emptyList(),
                    skipped = emptyList(),
                    searchQuery = "",
                    filterMode = ItemFilterMode.ALL,
                    riskFilter = RiskFilterMode.ALL,
                    statusMessage = "Prêt.",
                )
                else -> state
            }
        }
    }

    fun updateSearch(query: String) {
        _uiState.update { it.copy(searchQuery = query) }
    }

    fun updateFilterMode(mode: ItemFilterMode) {
        _uiState.update { it.copy(filterMode = mode) }
    }

    fun updateRiskFilter(filter: RiskFilterMode) {
        _uiState.update { it.copy(riskFilter = filter) }
    }

    fun updateSortField(field: ItemSortField) {
        _uiState.update { it.copy(sortField = field) }
    }

    fun toggleSortDirection() {
        _uiState.update { it.copy(sortDesc = !it.sortDesc) }
    }

    fun toggleItemChecked(path: String) {
        val state = _uiState.value
        val idx = state.items.indexOfFirst { it.path == path }
        if (idx < 0) return
        val target = state.items[idx]
        val nextChecked = !target.checked

        // Protège le dernier survivant d'un groupe (doublons / photos similaires).
        if (nextChecked && target.groupId != null) {
            val gid = target.groupId
            val groupItems = state.items.filter { it.groupId == gid }
            val checkedCount = groupItems.count { it.checked }
            if (checkedCount + 1 >= groupItems.size) {
                _uiState.update {
                    it.copy(
                        snackbarMessage = "Protégé : au moins un exemplaire de ce groupe doit rester conservé.",
                    )
                }
                return
            }
        }

        val updated = state.items.toMutableList()
        updated[idx] = target.copy(checked = nextChecked)
        _uiState.update { it.copy(items = updated) }
    }

    fun uncheckAll() {
        _uiState.update { state ->
            state.copy(items = state.items.map { it.copy(checked = false) })
        }
    }

    fun checkAll() {
        val tab = _uiState.value.activeScanTab
        if (tab == FfiTab.DUPLICATES || tab == FfiTab.SIMILAR_PHOTOS) return
        _uiState.update { state ->
            state.copy(items = state.items.map { it.copy(checked = true) })
        }
    }

    fun checkSafeOnly() {
        val tab = _uiState.value.activeScanTab
        if (tab == FfiTab.ORGANIZE || tab == FfiTab.SIMILAR_PHOTOS) return
        _uiState.update { state ->
            state.copy(
                items = state.items.map { item ->
                    item.copy(checked = item.riskLevel == FfiRiskLevel.SAFE)
                },
            )
        }
    }

    fun cancelCurrentOperation() {
        engine.cancelCurrentOperation()
        _uiState.update { it.copy(progressStage = "Annulation demandée…") }
    }

    fun runDashboardScan() {
        if (_uiState.value.isBusy) return
        if (!_uiState.value.hasStoragePermission) {
            _uiState.update {
                it.copy(snackbarMessage = "Autorisez d'abord l'accès au stockage.")
            }
            return
        }
        viewModelScope.launch {
            _uiState.update {
                it.copy(
                    isBusy = true,
                    progressStage = "Analyse du stockage…",
                    progressScanned = 0L,
                    progressFraction = 0.05f,
                )
            }
            val volumes = AndroidPlatform.listStorageVolumes(appContext)
            val ffiDisks = volumes.map {
                FfiDiskInfo(
                    name = it.name,
                    mount = it.mount,
                    total = it.totalBytes.coerceAtLeast(0L).toULong(),
                    available = it.availableBytes.coerceAtLeast(0L).toULong(),
                )
            }
            val callback = createProgressCallback()
            try {
                ScanForegroundService.startOrUpdate(appContext, "Analyse du tableau de bord…", 0L, 0.05f)
                val summary = withContext(Dispatchers.IO) {
                    engine.scanDashboard(ffiDisks, callback)
                }
                val trash = withContext(Dispatchers.IO) { engine.listTrash() }
                _uiState.update {
                    it.copy(
                        isBusy = false,
                        progressFraction = null,
                        storageVolumes = volumes,
                        trashItems = trash,
                        dashboardSummary = if (summary.cancelled) it.dashboardSummary else summary,
                        statusMessage = if (summary.cancelled) {
                            "Analyse annulée."
                        } else {
                            "Espace récupérable : ${formatBytesUnsigned(summary.reclaimableBytes)} (${summary.reclaimableCount} élément(s))."
                        },
                    )
                }
            } finally {
                ScanForegroundService.stop(appContext)
                _uiState.update { it.copy(isBusy = false, progressFraction = null) }
            }
        }
    }

    fun runActiveScan(folderOverride: String? = null) {
        if (_uiState.value.isBusy) return
        if (!_uiState.value.hasStoragePermission) {
            _uiState.update {
                it.copy(snackbarMessage = "Autorisez d'abord l'accès au stockage.")
            }
            return
        }
        val tab = _uiState.value.activeScanTab
        if (tab == FfiTab.DASHBOARD) {
            runDashboardScan()
            return
        }
        val targetFolder = folderOverride ?: _uiState.value.currentFolder
        if (folderOverride != null) {
            setCurrentFolder(folderOverride)
        }

        viewModelScope.launch {
            _uiState.update {
                it.copy(
                    isBusy = true,
                    items = emptyList(),
                    skipped = emptyList(),
                    progressStage = "Analyse en cours…",
                    progressScanned = 0L,
                    progressFraction = null,
                )
            }
            val callback = createProgressCallback()
            try {
                ScanForegroundService.startOrUpdate(appContext, "Analyse en cours…", 0L, null)
                val report = withContext(Dispatchers.IO) {
                    engine.runScan(tab, targetFolder, callback)
                }
                val status = if (report.cancelled) {
                    "Analyse annulée (${report.scannedCount} élément(s) parcouru(s))."
                } else {
                    val base = "${report.items.size} élément(s) · ${formatBytesUnsigned(report.totalBytes)}."
                    if (report.skipped.isNotEmpty()) {
                        "$base ${report.skipped.size} ignoré(s)."
                    } else {
                        base
                    }
                }
                _uiState.update {
                    it.copy(
                        isBusy = false,
                        progressFraction = null,
                        items = if (report.cancelled) emptyList() else report.items,
                        skipped = report.skipped,
                        statusMessage = status,
                    )
                }
            } finally {
                ScanForegroundService.stop(appContext)
                _uiState.update { it.copy(isBusy = false, progressFraction = null) }
            }
        }
    }

    fun navigateDiskFolder(path: String) {
        if (_uiState.value.isBusy) return
        runActiveScan(folderOverride = path)
    }

    fun navigateToParentFolder() {
        val current = File(_uiState.value.currentFolder)
        val root = File(storageRootPath)
        val parent = current.parentFile ?: return
        if (parent.absolutePath.length < root.absolutePath.length) {
            runActiveScan(folderOverride = storageRootPath)
        } else {
            runActiveScan(folderOverride = parent.absolutePath)
        }
    }

    fun setCurrentFolder(path: String) {
        _uiState.update {
            it.copy(
                currentFolder = path,
                items = emptyList(),
                skipped = emptyList(),
            )
        }
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { engine.setLastFolder(path) }.onSuccess { cfg ->
                _uiState.update { it.copy(config = cfg) }
            }
        }
    }

    fun openFolderPicker(target: FolderPickerTarget) {
        val initialPath = when (target) {
            FolderPickerTarget.SCAN_FOLDER -> _uiState.value.currentFolder
            FolderPickerTarget.EXCLUDED_DIR -> storageRootPath
        }
        _uiState.update {
            it.copy(
                folderPickerTarget = target,
                folderPickerPath = initialPath,
            )
        }
        loadFolderPickerEntries(initialPath)
    }

    fun dismissFolderPicker() {
        _uiState.update { it.copy(folderPickerTarget = null) }
    }

    fun browseFolderPicker(path: String) {
        _uiState.update { it.copy(folderPickerPath = path) }
        loadFolderPickerEntries(path)
    }

    private fun loadFolderPickerEntries(path: String) {
        viewModelScope.launch(Dispatchers.IO) {
            val entries = engine.listSubdirectories(path)
            _uiState.update { it.copy(folderPickerSubdirs = entries) }
        }
    }

    fun confirmFolderPickerSelection(path: String) {
        val target = _uiState.value.folderPickerTarget ?: return
        _uiState.update { it.copy(folderPickerTarget = null) }
        when (target) {
            FolderPickerTarget.SCAN_FOLDER -> setCurrentFolder(path)
            FolderPickerTarget.EXCLUDED_DIR -> addExcludedDir(path)
        }
    }

    fun requestConfirmAction(action: FfiActionKind) {
        val state = _uiState.value
        val items = if (action == FfiActionKind.EMPTY_BIN) emptyList() else state.selectedItems
        if (action != FfiActionKind.EMPTY_BIN && items.isEmpty()) return
        val isIrreversible = action == FfiActionKind.EMPTY_BIN || action == FfiActionKind.PERMANENT_DELETE
        _uiState.update {
            it.copy(
                pendingConfirm = PendingActionConfirm(
                    action = action,
                    tab = state.activeScanTab,
                    items = items,
                    isIrreversible = isIrreversible,
                ),
            )
        }
    }

    fun requestConfirmDeleteSingleTrashItem(item: FfiTrashedItem) {
        _uiState.update {
            it.copy(
                pendingConfirm = PendingActionConfirm(
                    action = FfiActionKind.PERMANENT_DELETE,
                    tab = FfiTab.CLEAN,
                    items = emptyList(),
                    isIrreversible = true,
                    singleTrashItemId = item.id,
                    singleTrashItemName = "${item.name} (${item.humanSize})",
                ),
            )
        }
    }

    fun dismissConfirmAction() {
        _uiState.update { it.copy(pendingConfirm = null) }
    }

    fun executeConfirmedAction() {
        val pending = _uiState.value.pendingConfirm ?: return
        _uiState.update { it.copy(pendingConfirm = null, isBusy = true, progressStage = "Opération en cours…") }

        viewModelScope.launch {
            try {
                if (pending.singleTrashItemId != null) {
                    val freed = withContext(Dispatchers.IO) {
                        engine.deleteTrashItemPermanently(pending.singleTrashItemId)
                    }
                    val trash = withContext(Dispatchers.IO) { engine.listTrash() }
                    val cfg = withContext(Dispatchers.IO) { engine.getConfig() }
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            trashItems = trash,
                            config = cfg,
                            storageVolumes = AndroidPlatform.listStorageVolumes(appContext),
                            snackbarMessage = "Élément supprimé définitivement (${formatBytesUnsigned(freed)}).",
                        )
                    }
                    return@launch
                }

                if (pending.action == FfiActionKind.EMPTY_BIN) {
                    val report = withContext(Dispatchers.IO) { engine.emptyTrash() }
                    val trash = withContext(Dispatchers.IO) { engine.listTrash() }
                    val cfg = withContext(Dispatchers.IO) { engine.getConfig() }
                    _uiState.update {
                        it.copy(
                            isBusy = false,
                            trashItems = trash,
                            config = cfg,
                            storageVolumes = AndroidPlatform.listStorageVolumes(appContext),
                            statusMessage = report.status,
                            snackbarMessage = report.status,
                        )
                    }
                    return@launch
                }

                val allItems = _uiState.value.items
                val report = withContext(Dispatchers.IO) {
                    engine.performAction(pending.tab, pending.action, pending.items, allItems)
                }
                val removedSet = report.removedPaths.toSet()
                val mediaRefreshPaths = buildList {
                    addAll(report.removedPaths)
                    if (pending.action == FfiActionKind.ORGANIZE) {
                        pending.items.mapNotNullTo(this) { it.targetPreview }
                    }
                }
                AndroidPlatform.notifyMediaScanner(appContext, mediaRefreshPaths)

                val cfg = withContext(Dispatchers.IO) { engine.getConfig() }
                val trash = withContext(Dispatchers.IO) { engine.listTrash() }
                _uiState.update { state ->
                    state.copy(
                        isBusy = false,
                        items = state.items.filterNot { it.path in removedSet },
                        skipped = report.skipped,
                        config = cfg,
                        trashItems = trash,
                        storageVolumes = AndroidPlatform.listStorageVolumes(appContext),
                        statusMessage = report.status,
                        snackbarMessage = report.status,
                    )
                }
            } catch (e: CleanerException) {
                val msg = (e as? CleanerException.Message)?.detail ?: (e.message ?: "Erreur inattendue")
                _uiState.update { it.copy(isBusy = false, snackbarMessage = msg) }
            } catch (e: Exception) {
                _uiState.update { it.copy(isBusy = false, snackbarMessage = e.message ?: "Erreur inattendue") }
            }
        }
    }

    fun undoLastOrganize() {
        if (_uiState.value.isBusy) return
        viewModelScope.launch {
            _uiState.update { it.copy(isBusy = true, progressStage = "Annulation du rangement…") }
            try {
                val report = withContext(Dispatchers.IO) { engine.undoLastOrganize() }
                val cfg = withContext(Dispatchers.IO) { engine.getConfig() }
                _uiState.update {
                    it.copy(
                        isBusy = false,
                        items = emptyList(),
                        skipped = report.skipped,
                        config = cfg,
                        statusMessage = report.status,
                        snackbarMessage = report.status,
                    )
                }
            } catch (e: CleanerException) {
                val msg = (e as? CleanerException.Message)?.detail ?: "Annulation impossible."
                _uiState.update { it.copy(isBusy = false, snackbarMessage = msg) }
            }
        }
    }

    fun refreshTrash() {
        viewModelScope.launch(Dispatchers.IO) {
            val list = engine.listTrash()
            _uiState.update { it.copy(trashItems = list) }
        }
    }

    fun restoreTrashItem(id: String) {
        viewModelScope.launch {
            try {
                val restoredPath = withContext(Dispatchers.IO) { engine.restoreTrashItem(id) }
                AndroidPlatform.notifyMediaScanner(appContext, listOf(restoredPath))
                val list = withContext(Dispatchers.IO) { engine.listTrash() }
                val cfg = withContext(Dispatchers.IO) { engine.getConfig() }
                _uiState.update {
                    it.copy(
                        trashItems = list,
                        config = cfg,
                        storageVolumes = AndroidPlatform.listStorageVolumes(appContext),
                        snackbarMessage = "Fichier restauré à son emplacement d'origine.",
                    )
                }
            } catch (e: CleanerException) {
                val msg = (e as? CleanerException.Message)?.detail ?: "Restauration impossible."
                _uiState.update { it.copy(snackbarMessage = msg) }
            }
        }
    }

    fun setTheme(mode: FfiThemeMode) {
        mutateConfig { engine.setTheme(mode) }
    }

    fun updateScanParams(
        minMb: Long? = null,
        days: Long? = null,
        byMonth: Boolean? = null,
        similarThreshold: Int? = null,
    ) {
        val cfg = _uiState.value.config ?: return
        val nextMinMb = (minMb ?: cfg.minMb.toLong()).coerceAtLeast(1L).toULong()
        val nextDays = (days ?: cfg.days.toLong()).coerceAtLeast(1L).toULong()
        val nextByMonth = byMonth ?: cfg.byMonth
        val nextThreshold = (similarThreshold ?: cfg.similarThreshold.toInt()).coerceIn(0, 20).toUInt()
        mutateConfig {
            engine.setScanParams(nextMinMb, nextDays, nextByMonth, nextThreshold)
        }
    }

    fun addExcludedDir(dir: String) {
        mutateConfig("Dossier ajouté aux exclusions.") { engine.addExcludedDir(dir) }
    }

    fun removeExcludedDir(dir: String) {
        mutateConfig("Dossier retiré des exclusions.") { engine.removeExcludedDir(dir) }
    }

    fun setReminder(enabled: Boolean, intervalDays: Int) {
        mutateConfig { engine.setReminder(enabled, intervalDays.coerceAtLeast(1).toUInt()) }
    }

    fun snoozeReminder(days: Int = 3) {
        mutateConfig("Rappel reporté de $days jours.") { engine.snoozeReminder(days.toUInt()) }
    }

    fun resetReminderSnooze() {
        mutateConfig { engine.resetReminderSnooze() }
    }

    fun clearHistory() {
        mutateConfig("Historique effacé.") { engine.clearHistory() }
    }

    fun upsertCustomRule(rule: FfiCustomRule) {
        mutateConfig("Règle enregistrée.") { engine.upsertCustomRule(rule) }
    }

    fun deleteCustomRule(ruleId: ULong) {
        mutateConfig("Règle supprimée.") { engine.deleteCustomRule(ruleId) }
    }

    fun toggleCustomRule(ruleId: ULong, enabled: Boolean) {
        mutateConfig { engine.toggleCustomRule(ruleId, enabled) }
    }

    fun exportCurrentResultsCsv() {
        val items = _uiState.value.items
        if (items.isEmpty()) {
            _uiState.update { it.copy(snackbarMessage = "Aucun résultat à exporter.") }
            return
        }
        viewModelScope.launch {
            try {
                val outPath = File(appContext.cacheDir, "rapport_ultimaterustcleaner.csv").absolutePath
                withContext(Dispatchers.IO) {
                    engine.exportCsvToFile(items, outPath)
                }
                AndroidPlatform.shareFile(
                    context = appContext,
                    path = outPath,
                    mimeType = "text/csv",
                    title = "Partager le rapport CSV",
                ).onFailure { err ->
                    _uiState.update {
                        it.copy(snackbarMessage = "Partage impossible : ${err.message}")
                    }
                }
            } catch (e: Exception) {
                _uiState.update {
                    it.copy(snackbarMessage = "Export CSV impossible : ${e.message}")
                }
            }
        }
    }

    fun openFile(path: String) {
        AndroidPlatform.openFileExternally(appContext, path).onFailure { err ->
            _uiState.update {
                it.copy(snackbarMessage = "Ouverture impossible : ${err.message}")
            }
        }
    }

    private fun mutateConfig(successMessage: String? = null, block: () -> FfiConfigSnapshot) {
        viewModelScope.launch {
            try {
                val updated = withContext(Dispatchers.IO) { block() }
                _uiState.update {
                    it.copy(
                        config = updated,
                        snackbarMessage = successMessage ?: it.snackbarMessage,
                    )
                }
            } catch (e: CleanerException) {
                val msg = (e as? CleanerException.Message)?.detail ?: "Sauvegarde impossible."
                _uiState.update { it.copy(snackbarMessage = msg) }
            }
        }
    }

    private fun createProgressCallback(): ScanProgressCallback {
        var lastServicePushMs = 0L
        return object : ScanProgressCallback {
            override fun onProgress(scanned: ULong, stage: String, fraction: Float?) {
                val scannedLong = scanned.toLong()
                _uiState.update {
                    it.copy(
                        progressScanned = scannedLong,
                        progressStage = stage,
                        progressFraction = fraction,
                    )
                }
                val now = SystemClock.elapsedRealtime()
                if (now - lastServicePushMs >= 450L) {
                    lastServicePushMs = now
                    ScanForegroundService.startOrUpdate(appContext, stage, scannedLong, fraction)
                }
            }
        }
    }
}
