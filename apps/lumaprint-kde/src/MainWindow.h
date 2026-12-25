// Main window of lumaprint-kde: a KXmlGuiWindow (menus/toolbars from lumaprint-kdeui.rc,
// configurable shortcuts and toolbars) around the colour-managed sheet canvas, with the
// image pool, the sheet list and the four settings panels as dock widgets.
#pragma once

#include "Bridge.h"

#include <KXmlGuiWindow>

#include <QColorSpace>
#include <QJsonObject>
#include <QPointer>
#include <QList>
#include <QTimer>

#include <optional>

class QAction;
class QActionGroup;
class QComboBox;
class QDockWidget;
class QLabel;
class QProgressBar;
class QToolButton;
class KSelectAction;
class KToggleAction;

namespace lumaprint {

class CanvasWindow;
class OutputPanel;
class LayoutPanel;
class PoolDock;
class SheetsDock;

class MainWindow : public KXmlGuiWindow {
    Q_OBJECT
public:
    explicit MainWindow(const QStringList& initialPaths = {}, QWidget* parent = nullptr);
    ~MainWindow() override;

    /// Adds image files and folders to the pool (folders are scanned; large folders ask first).
    void importPaths(const QStringList& paths);
    /// Imports `files` on a thread; `place` ({start_page, target_slot}) puts them onto sheets.
    void startImport(const QStringList& files, const QJsonValue& place);
    /// Developer aid (LUMAPRINT_KDE_SNAPSHOT): saves the window and the canvas as PNG files.
    void saveSnapshot(const QString& dir);
    void overviewDemo() {
        m_bridge->query("demo_overview");
        m_bridge->notifyIfChanged();
    }
    void importDemo(bool distribute) {
        m_bridge->exec(QJsonValue(QStringLiteral("AddDemoImages")));
        if (distribute) {
            m_bridge->exec("AutoDistributePoolImages", QJsonObject{{QStringLiteral("only_unassigned"), true}});
        }
    }

protected:
    void dragEnterEvent(QDragEnterEvent* event) override;
    void dropEvent(QDropEvent* event) override;
    bool eventFilter(QObject* watched, QEvent* event) override;
    bool event(QEvent* event) override;
    void saveNewToolbarConfig() override;
    void closeEvent(QCloseEvent* event) override;

private:
    void setupActions();
    void setupDocks();
    void createCanvas();
    QColorSpace desiredSurfaceSpace() const;
    void onSurfaceColorSpace(const QColorSpace& applied);
    void refresh();
    void applyContainerTitles();
    void updateImportProgress(const QJsonObject& status);
    void refreshZoom();
    void updateScreenScale();
    void showNotice(bool error, const QString& text);
    void forwardKey(QKeyEvent* event);

    // actions
    void addImages();
    void addFolder();
    void openUserGuide();
    void showAbout();
    void calibrateScreen();
    void resetAllSettings();
    void openCrop(quint64 imageId);
    void openTemplateStudio(bool editCurrent);
    void showCanvasContextMenu(const QJsonObject& context, int page, const QPoint& globalPos);
    void startCanvasDrag(const QJsonObject& payload);
    void filesDropped(const QStringList& paths, int page, int slot);
    /// Image files of `paths` with folders expanded; nullopt when the user cancels the import
    /// of a large folder.
    std::optional<QStringList> expandPaths(const QStringList& paths);

    /// The image the image actions apply to: the selected frame's image, else the selected
    /// pool image (0 if none).
    quint64 currentImageId() const;
    QJsonObject poolEntry(quint64 id) const;
    void imageAction(const char* name, QJsonObject args, bool needsSlot = false);

    Bridge* m_bridge;
    QJsonObject m_state;
    QJsonObject m_probe;

    QPointer<CanvasWindow> m_canvas;
    QWidget* m_container = nullptr;
    QWidget* m_central = nullptr;
    QString m_noticeText; // shown again when the canvas is re-created
    bool m_noticeError = false;
    class QTimer* m_dragLeaveDelay = nullptr;
    QTimer m_noticeTimer;
    QString m_surfaceMode;

    PoolDock* m_pool = nullptr;
    SheetsDock* m_sheets = nullptr;
    OutputPanel* m_output = nullptr;
    LayoutPanel* m_layout = nullptr;
    QDockWidget* m_layoutDock = nullptr;
    QDockWidget* m_poolDock = nullptr;
    QDockWidget* m_sheetsDock = nullptr;

    QLabel* m_warning = nullptr;
    QLabel* m_spaceLabel = nullptr;
    QLabel* m_zoomLabel = nullptr;
    QComboBox* m_zoomCombo = nullptr;

    QAction* m_undo = nullptr;
    QAction* m_redo = nullptr;
    QAction* m_delete = nullptr;
    QAction* m_single = nullptr;
    QAction* m_all = nullptr;
    KToggleAction* m_guides = nullptr;
    KToggleAction* m_rulers = nullptr;
    KToggleAction* m_softproof = nullptr;
    KToggleAction* m_paperWhite = nullptr;
    KToggleAction* m_gamut = nullptr;
    KSelectAction* m_unit = nullptr;
    KSelectAction* m_backdrop = nullptr;
    KSelectAction* m_displaySpace = nullptr;
    QAction* m_displayStatus = nullptr;
    QAction* m_fit = nullptr;
    QAction* m_fill = nullptr;
    QAction* m_crop = nullptr;
    QAction* m_alignMenu = nullptr;
    QList<QAction*> m_alignActions;
    QList<QAction*> m_imageActions;
    QAction* m_removeFromSlot = nullptr;
    QAction* m_removeSheet = nullptr;
    QAction* m_distribute = nullptr;

    QTimer m_autosave;
    bool m_refreshing = false;
    bool m_refreshAgain = false;
    QList<quint64> m_importJobs;
    QProgressBar* m_importBar = nullptr;
    QToolButton* m_importCancel = nullptr; // a refresh was requested while refreshing
};

} // namespace lumaprint
