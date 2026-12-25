#include "MainWindow.h"

#include "ImageIcons.h"

#include "CanvasWindow.h"
#include "ColorPanel.h"
#include "CropDialog.h"
#include "FrameSizeDialog.h"
#include "LayoutPanel.h"
#include "OutputPanel.h"
#include "PoolDock.h"
#include "PrinterPanel.h"
#include "SheetsDock.h"
#include "TemplateStudioDialog.h"
#include "Widgets.h"

#include <KAboutApplicationDialog>
#include <KAboutData>
#include <KActionCollection>
#include <KActionMenu>
#include <KColorSchemeManager>
#include <KColorSchemeMenu>
#include <KHelpMenu>
#include <KXMLGUIFactory>
#include <KMessageBox>
#include <KColorScheme>
#include <KConfigGroup>
#include <KSharedConfig>
#include <KSelectAction>
#include <KStandardAction>
#include <KToggleAction>

#include <QActionGroup>
#include <QApplication>
#include <QCloseEvent>
#include <QComboBox>
#include <QDesktopServices>
#include <QDialog>
#include <QDialogButtonBox>
#include <QDockWidget>
#include <QScopedValueRollback>
#include <QTimer>
#include <QToolButton>
#include <QProgressBar>
#include <QLoggingCategory>
#include <QDrag>
#include <QDragEnterEvent>
#include <QFileDialog>
#include <QFile>
#include <QFileInfo>
#include <QHBoxLayout>
#include <QKeyEvent>
#include <QLabel>
#include <QMenu>
#include <QMimeData>
#include <QPainter>
#include <QPushButton>
#include <QScreen>
#include <QScrollArea>
#include <QStandardPaths>
#include <QStatusBar>
#include <QStyle>
#include <QUrl>
#include <QVBoxLayout>
#include <QWidgetAction>
#include <QWindow>

#include <algorithm>
#include <cmath>

Q_DECLARE_LOGGING_CATEGORY(lcDnd)

namespace lumaprint {

namespace {

constexpr int kLargeFolder = 50;
constexpr double kNominalPxPerMm = 96.0 / 25.4;

QColorSpace spaceForKey(const QString& key) {
    if (key == QStringLiteral("DisplayP3")) {
        return QColorSpace(QColorSpace::DisplayP3);
    }
    if (key == QStringLiteral("AdobeRgb1998")) {
        return QColorSpace(QColorSpace::AdobeRgb);
    }
    return QColorSpace(QColorSpace::SRgb);
}

QString keyForSpace(const QColorSpace& space) {
    switch (space.primaries()) {
    case QColorSpace::Primaries::DciP3D65:
        return QStringLiteral("DisplayP3");
    case QColorSpace::Primaries::AdobeRgb:
        return QStringLiteral("AdobeRgb1998");
    default:
        return QStringLiteral("Srgb");
    }
}

QString spaceName(const QString& key) {
    if (key == QStringLiteral("DisplayP3")) {
        return QStringLiteral("Display P3");
    }
    if (key == QStringLiteral("AdobeRgb1998")) {
        return QStringLiteral("Adobe RGB (1998)");
    }
    return QStringLiteral("sRGB");
}

QWidget* scrollable(QWidget* panel, QWidget* parent) {
    auto* area = new QScrollArea(parent);
    area->setWidget(panel);
    area->setWidgetResizable(true);
    area->setFrameShape(QFrame::NoFrame);
    area->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    // The dock is never narrower than the panel needs (fields would be cut off otherwise).
    const int scrollBar = area->style()->pixelMetric(QStyle::PM_ScrollBarExtent);
    area->setMinimumWidth(panel->minimumSizeHint().width() + scrollBar + 4);
    return area;
}

/// Screen calibration (egui "Calibrate screen…"): a bar that should be 100 mm long.
class CalibrationBar : public QWidget {
public:
    explicit CalibrationBar(double pxPerMm, QWidget* parent) : QWidget(parent), m_ppm(pxPerMm) {
        setMinimumSize(static_cast<int>(std::ceil(100.0 * m_ppm)) + 8, 34);
    }
    double barLength() const { return 100.0 * m_ppm; }

protected:
    void paintEvent(QPaintEvent*) override {
        QPainter p(this);
        p.setRenderHint(QPainter::Antialiasing);
        p.setPen(QPen(palette().color(QPalette::WindowText), 2.0));
        const double y = height() / 2.0;
        const double x0 = 4.0;
        const double len = barLength();
        p.drawLine(QPointF(x0, y), QPointF(x0 + len, y));
        for (int i = 0; i <= 10; ++i) {
            const double x = x0 + len * i / 10.0;
            const double h = (i % 5 == 0) ? 12.0 : 6.0;
            p.drawLine(QPointF(x, y - h), QPointF(x, y + h));
        }
    }

private:
    double m_ppm;
};

} // namespace

// ------------------------------------------------------------------------------- setup

MainWindow::MainWindow(const QStringList& initialPaths, QWidget* parent)
    : KXmlGuiWindow(parent), m_bridge(new Bridge(true, this)) {
    setObjectName(QStringLiteral("LumaPrintMainWindow"));
    setAcceptDrops(true);
    // Colour schemes of KDE (Settings → Colour Scheme); the choice is stored per application.
    KColorSchemeManager::instance();

    m_probe = m_bridge->queryObject("wayland_probe");
    m_state = m_bridge->queryObject("state");

    m_central = new QWidget(this);
    auto* centralLayout = new QVBoxLayout(m_central);
    centralLayout->setContentsMargins(0, 0, 0, 0);
    centralLayout->setSpacing(0);
    setCentralWidget(m_central);
    // Notices float over the top of the canvas (drawn by it, see CanvasWindow::showNotice)
    // instead of pushing it down.
    m_noticeTimer.setSingleShot(true);
    connect(&m_noticeTimer, &QTimer::timeout, this, [this] {
        m_noticeText.clear();
        if (m_canvas) {
            m_canvas->hideNotice();
        }
    });

    m_warning = new QLabel(statusBar());
    m_spaceLabel = new QLabel(statusBar());
    m_zoomLabel = new QLabel(statusBar());
    m_spaceLabel->setToolTip(T("Colour space of the canvas surface (the rest of the window is sRGB)"));
    statusBar()->addWidget(m_warning, 1);
    m_importBar = new QProgressBar(statusBar());
    m_importBar->setRange(0, 1000);
    m_importBar->setMaximumWidth(260);
    m_importBar->setVisible(false);
    m_importCancel = new QToolButton(statusBar());
    m_importCancel->setIcon(QIcon::fromTheme(QStringLiteral("process-stop")));
    m_importCancel->setToolTip(T("Cancel the import (images added so far stay in the pool)"));
    m_importCancel->setAutoRaise(true);
    m_importCancel->setVisible(false);
    connect(m_importCancel, &QToolButton::clicked, this, [this] {
        for (quint64 id : std::as_const(m_importJobs)) {
            m_bridge->cancelJob(id);
        }
    });
    statusBar()->addPermanentWidget(m_importBar);
    statusBar()->addPermanentWidget(m_importCancel);
    statusBar()->addPermanentWidget(m_spaceLabel);
    statusBar()->addPermanentWidget(m_zoomLabel);

    setupDocks();
    setupActions();
    createCanvas();

    setupGUI(QSize(1440, 900), Default, QStringLiteral("lumaprint-kdeui.rc"));
    // The side columns keep the full height; a dock at the top or bottom spans only the canvas
    // (a filmstrip for the sheet list under the sheet view). Set after setupGUI(): the saved
    // window state carries the corners too.
    setCorner(Qt::TopLeftCorner, Qt::LeftDockWidgetArea);
    setCorner(Qt::BottomLeftCorner, Qt::LeftDockWidgetArea);
    setCorner(Qt::TopRightCorner, Qt::RightDockWidgetArea);
    setCorner(Qt::BottomRightCorner, Qt::RightDockWidgetArea);
    // Docks jump into place instead of sliding: while a dock is dragged over the canvas, a
    // sliding gap keeps changing which surface (canvas or main window) is under the pointer.
    setDockOptions(dockOptions() & ~QMainWindow::AnimatedDocks);
    m_dragLeaveDelay = new QTimer(this);
    m_dragLeaveDelay->setSingleShot(true);
    m_dragLeaveDelay->setInterval(80);
    connect(m_dragLeaveDelay, &QTimer::timeout, this, [this] {
        QDragLeaveEvent leave;
        KXmlGuiWindow::event(&leave);
    });

    // A dock saved as floating is restored before the main window is mapped. On Wayland its
    // window then never appears although Qt counts it as visible; showing it again once the
    // main window is up brings it back.
    QTimer::singleShot(0, this, [this] {
        // Docks added after a window state was saved are appended below the others by Qt.
        // Version 2 split "Print & export" into Print and Export: put those as tabs next to
        // color management once (KXmlGui restores the saved state only when the window shows).
        KConfigGroup docks(KSharedConfig::openStateConfig(), QStringLiteral("Docks"));
        if (docks.readEntry("LayoutVersion", 0) < 2) {
            QDockWidget* previous = findChild<QDockWidget*>(QStringLiteral("colorDock"));
            for (const char* name : {"printDock", "exportDock"}) {
                auto* dock = findChild<QDockWidget*>(QString::fromLatin1(name));
                if (dock && previous && !previous->isFloating() &&
                    dockWidgetArea(previous) != Qt::NoDockWidgetArea) {
                    tabifyDockWidget(previous, dock);
                }
                previous = dock;
            }
            if (auto* layout = findChild<QDockWidget*>(QStringLiteral("layoutDock"))) {
                layout->raise();
            }
            docks.writeEntry("LayoutVersion", 2);
            docks.config()->syncNow();
        }
        for (QDockWidget* dock : findChildren<QDockWidget*>()) {
            if (dock->isFloating() && dock->isVisible()) {
                dock->hide();
                dock->show();
            }
        }
    });
    applyContainerTitles();

    connect(m_bridge, &Bridge::changed, this, &MainWindow::refresh);
    connect(m_bridge, &Bridge::notice, this, &MainWindow::showNotice);
    connect(m_bridge, &Bridge::jobProgress, this, &MainWindow::updateImportProgress);
    connect(m_bridge, &Bridge::jobFinished, this, &MainWindow::updateImportProgress);
    m_autosave.setInterval(1000);
    connect(&m_autosave, &QTimer::timeout, this, [this] { m_bridge->query("save_settings"); });
    m_autosave.start();
    qApp->installEventFilter(this);

    refresh();
    if (!initialPaths.isEmpty()) {
        QTimer::singleShot(0, this, [this, initialPaths] { importPaths(initialPaths); });
    }
}

MainWindow::~MainWindow() {
    qApp->removeEventFilter(this);
}

void MainWindow::setupDocks() {
    auto makeDock = [this](const QString& name, const QString& title, QWidget* content,
                           Qt::DockWidgetArea area) {
        auto* dock = new QDockWidget(title, this);
        dock->setObjectName(name);
        dock->setWidget(content);
        dock->setFeatures(QDockWidget::DockWidgetMovable | QDockWidget::DockWidgetClosable |
                          QDockWidget::DockWidgetFloatable);
        addDockWidget(area, dock);
        connect(dock, &QDockWidget::topLevelChanged, dock, [dock](bool floating) {
            qCDebug(lcDnd) << dock->objectName() << "floating" << floating;
        });
        connect(dock, &QDockWidget::dockLocationChanged, dock, [dock](Qt::DockWidgetArea a) {
            qCDebug(lcDnd) << dock->objectName() << "docked at" << a;
        });
        return dock;
    };

    m_pool = new PoolDock(m_bridge, this);
    m_poolDock = makeDock(QStringLiteral("poolDock"), T("Image pool"), m_pool, Qt::LeftDockWidgetArea);
    connect(m_pool, &PoolDock::addRequested, this, &MainWindow::addImages);
    connect(m_pool, &PoolDock::importRequested, this, &MainWindow::importPaths);
    connect(m_pool, &PoolDock::cropRequested, this, &MainWindow::openCrop);
    connect(m_poolDock, &QDockWidget::dockLocationChanged, this, [this](Qt::DockWidgetArea a) {
        m_pool->setHorizontal(a == Qt::TopDockWidgetArea || a == Qt::BottomDockWidgetArea);
    });

    m_sheets = new SheetsDock(m_bridge, this);
    m_sheetsDock = makeDock(QStringLiteral("sheetsDock"), T("Sheet list"), m_sheets, Qt::LeftDockWidgetArea);
    connect(m_sheetsDock, &QDockWidget::dockLocationChanged, this, [this](Qt::DockWidgetArea a) {
        m_sheets->setHorizontal(a == Qt::TopDockWidgetArea || a == Qt::BottomDockWidgetArea);
    });

    auto* printer = new PrinterPanel(m_bridge, this);
    auto* printerDock = makeDock(QStringLiteral("printerDock"), T("Printer"), scrollable(printer, this),
                                 Qt::RightDockWidgetArea);
    m_layout = new LayoutPanel(m_bridge, this);
    m_layoutDock = makeDock(QStringLiteral("layoutDock"), T("Sheet layout"), scrollable(m_layout, this),
                            Qt::RightDockWidgetArea);
    connect(m_layout, &LayoutPanel::openTemplateStudio, this, &MainWindow::openTemplateStudio);
    auto* color = new ColorPanel(m_bridge, this);
    auto* colorDock = makeDock(QStringLiteral("colorDock"), T("Color management"), scrollable(color, this),
                               Qt::RightDockWidgetArea);
    m_output = new OutputPanel(m_bridge, this);
    auto* printDock = makeDock(QStringLiteral("printDock"), T("Print"), scrollable(m_output->printPage(), this),
                               Qt::RightDockWidgetArea);
    auto* exportDock = makeDock(QStringLiteral("exportDock"), T("Export"),
                                scrollable(m_output->exportPage(), this), Qt::RightDockWidgetArea);

    setTabPosition(Qt::RightDockWidgetArea, QTabWidget::East);
    tabifyDockWidget(printerDock, m_layoutDock);
    tabifyDockWidget(m_layoutDock, colorDock);
    tabifyDockWidget(colorDock, printDock);
    tabifyDockWidget(printDock, exportDock);
    m_layoutDock->raise();
    resizeDocks({m_poolDock, printerDock}, {300, 380}, Qt::Horizontal);
    m_pool->setHorizontal(false);
    m_sheets->setHorizontal(false);
}

void MainWindow::setupActions() {
    KActionCollection* ac = actionCollection();

    // --- File ------------------------------------------------------------------------
    QAction* add = KStandardAction::open(this, &MainWindow::addImages, ac);
    add->setText(T("Add images…"));
    add->setToolTip(T("Choose images or folders to add to the image pool (or drag and drop them here)"));
    QAction* addFolder = ac->addAction(QStringLiteral("add_folder"), this, &MainWindow::addFolder);
    addFolder->setText(T("Add folder…"));
    addFolder->setIcon(QIcon::fromTheme(QStringLiteral("folder-open")));
    ac->setDefaultShortcut(addFolder, QKeySequence(Qt::CTRL | Qt::SHIFT | Qt::Key_O));
    QAction* exportAct = ac->addAction(QStringLiteral("file_export"), m_output, &OutputPanel::exportFile);
    exportAct->setText(T("Export 16-bit sheet…"));
    exportAct->setIcon(QIcon::fromTheme(QStringLiteral("document-export")));
    ac->setDefaultShortcut(exportAct, QKeySequence(Qt::CTRL | Qt::Key_E));
    KStandardAction::print(m_output, &OutputPanel::print, ac);
    KStandardAction::quit(this, &QWidget::close, ac);

    // --- Edit ------------------------------------------------------------------------
    m_undo = KStandardAction::undo(this, [this] { m_bridge->exec(QJsonValue(QStringLiteral("Undo"))); }, ac);
    m_redo = KStandardAction::redo(this, [this] { m_bridge->exec(QJsonValue(QStringLiteral("Redo"))); }, ac);
    ac->setDefaultShortcuts(m_redo, {QKeySequence(Qt::CTRL | Qt::SHIFT | Qt::Key_Z), QKeySequence(Qt::CTRL | Qt::Key_Y)});
    m_delete = ac->addAction(QStringLiteral("delete_selection"), this,
                             [this] { m_bridge->action(QJsonValue(QStringLiteral("DeleteSelection"))); });
    m_delete->setText(T("Delete selection"));
    m_delete->setToolTip(T("Empties the selected frame, or removes the selected image from the pool"));
    m_delete->setIcon(QIcon::fromTheme(QStringLiteral("edit-delete")));
    ac->setDefaultShortcut(m_delete, QKeySequence(Qt::Key_Delete));

    // --- Sheet -----------------------------------------------------------------------
    auto activePage = [this] { return m_state.value(QStringLiteral("active_page")).toInt(); };
    QAction* newSheet = ac->addAction(QStringLiteral("sheet_new"), this, [this] {
        m_bridge->exec("AddPage", QJsonObject{{QStringLiteral("initial_image_id"), QJsonValue()}});
    });
    newSheet->setText(T("New sheet"));
    newSheet->setIcon(QIcon::fromTheme(QStringLiteral("document-new")));
    ac->setDefaultShortcut(newSheet, QKeySequence(Qt::CTRL | Qt::Key_N));
    QAction* dup = ac->addAction(QStringLiteral("sheet_duplicate"), this, [this, activePage] {
        m_bridge->exec("DuplicatePage", QJsonObject{{QStringLiteral("page_index"), activePage()}});
    });
    dup->setText(T("Duplicate sheet"));
    dup->setIcon(QIcon::fromTheme(QStringLiteral("edit-copy")));
    QAction* clear = ac->addAction(QStringLiteral("sheet_clear"), this, [this, activePage] {
        m_bridge->exec("ClearPageSlots", QJsonObject{{QStringLiteral("page_index"), activePage()}});
    });
    clear->setText(T("Clear sheet"));
    clear->setIcon(QIcon::fromTheme(QStringLiteral("edit-clear")));
    m_removeSheet = ac->addAction(QStringLiteral("sheet_remove"), this, [this, activePage] {
        m_bridge->exec("RemovePage", QJsonObject{{QStringLiteral("page_index"), activePage()}});
    });
    m_removeSheet->setText(T("Remove sheet (images stay in the pool)"));
    m_removeSheet->setIcon(QIcon::fromTheme(QStringLiteral("edit-table-delete-row")));
    m_distribute = ac->addAction(QStringLiteral("distribute_pool"), this, [this] {
        m_bridge->exec("AutoDistributePoolImages", QJsonObject{{QStringLiteral("only_unassigned"), true}});
    });
    m_distribute->setText(T("Distribute pool onto sheets"));
    m_distribute->setToolTip(
        T("Automatically distributes pool images onto free slots and adds new sheets when needed"));
    m_distribute->setIcon(QIcon::fromTheme(QStringLiteral("distribute-randomize")));

    // --- View ------------------------------------------------------------------------
    auto* viewGroup = new QActionGroup(this);
    m_single = ac->addAction(QStringLiteral("view_single"), this, [this] {
        m_bridge->exec("SetCanvasViewMode", QStringLiteral("SinglePage"));
    });
    m_single->setText(T("Single sheet"));
    m_single->setIcon(QIcon::fromTheme(QStringLiteral("view-preview")));
    m_single->setCheckable(true);
    ac->setDefaultShortcut(m_single, QKeySequence(Qt::CTRL | Qt::Key_1));
    m_all = ac->addAction(QStringLiteral("view_all"), this, [this] {
        m_bridge->exec("SetCanvasViewMode", QStringLiteral("AllPagesOverview"));
    });
    m_all->setText(T("All sheets"));
    m_all->setIcon(QIcon::fromTheme(QStringLiteral("view-list-icons")));
    m_all->setCheckable(true);
    ac->setDefaultShortcut(m_all, QKeySequence(Qt::CTRL | Qt::Key_2));
    viewGroup->addAction(m_single);
    viewGroup->addAction(m_all);

    KStandardAction::zoomIn(this, [this] { if (m_canvas) m_canvas->zoomIn(); }, ac);
    KStandardAction::zoomOut(this, [this] { if (m_canvas) m_canvas->zoomOut(); }, ac);
    QAction* fit = KStandardAction::fitToPage(this, [this] { if (m_canvas) m_canvas->fitToWindow(); }, ac);
    fit->setText(T("Fit to window"));
    ac->setDefaultShortcut(fit, QKeySequence(Qt::CTRL | Qt::Key_0));
    QAction* actual = KStandardAction::actualSize(this, [this] { if (m_canvas) m_canvas->actualSize(); }, ac);
    actual->setText(T("Actual size (100 %)"));
    ac->setDefaultShortcuts(actual, {}); // Ctrl+0 is "Fit to window" (as in the egui shell)
    actual->setToolTip(T("Shows the paper in its real size (calibrate under Settings)"));

    m_zoomCombo = new QComboBox(this);
    m_zoomCombo->setToolTip(T("Zoom"));
    m_zoomCombo->addItem(T("Fit"), 0.0);
    for (double z : {0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0, 6.0}) {
        m_zoomCombo->addItem(QStringLiteral("%1 %").arg(qRound(z * 100.0)), z);
    }
    m_zoomCombo->setSizeAdjustPolicy(QComboBox::AdjustToContents);
    connect(m_zoomCombo, &QComboBox::activated, this, [this](int index) {
        if (!m_canvas) {
            return;
        }
        const double z = m_zoomCombo->itemData(index).toDouble();
        if (z <= 0.0) {
            m_canvas->fitToWindow();
        } else {
            m_canvas->setRealFactor(z);
        }
    });
    auto* zoomAction = new QWidgetAction(this);
    zoomAction->setDefaultWidget(m_zoomCombo);
    zoomAction->setText(T("Zoom"));
    ac->addAction(QStringLiteral("zoom_combo"), zoomAction);

    auto viewToggle = [this, ac](const char* name, const QString& text, const char* icon,
                                 const QKeySequence& key, auto handler) {
        auto* a = new KToggleAction(QIcon::fromTheme(QString::fromLatin1(icon)), text, this);
        ac->addAction(QString::fromLatin1(name), a);
        if (!key.isEmpty()) {
            ac->setDefaultShortcut(a, key);
        }
        connect(a, &QAction::triggered, this, [this, handler](bool on) {
            if (!m_refreshing) {
                handler(on);
            }
        });
        return a;
    };
    m_guides = viewToggle("view_slot_frames", T("Slot frames"), "view-grid", QKeySequence(Qt::CTRL | Qt::Key_G),
                          [this](bool on) {
                              m_bridge->action("SetViewState", QJsonObject{{QStringLiteral("ShowSlotGuides"), on}});
                          });
    m_rulers = viewToggle("view_rulers", T("Rulers"), "measure", QKeySequence(Qt::CTRL | Qt::Key_R), [this](bool on) {
        m_bridge->action("SetViewState", QJsonObject{{QStringLiteral("ShowRulers"), on}});
    });
    auto softproofOp = [this](const char* field, bool on) {
        m_bridge->op("color.softproof", QJsonObject{{QString::fromLatin1(field), on}});
    };
    m_softproof = viewToggle("view_softproof", T("Soft proof"), "color-management",
                             QKeySequence(Qt::CTRL | Qt::SHIFT | Qt::Key_S),
                             [softproofOp](bool on) { softproofOp("enabled", on); });
    m_paperWhite = viewToggle("view_paper_white", T("Simulate paper white"), "color-picker-white",
                              QKeySequence(Qt::CTRL | Qt::SHIFT | Qt::Key_W),
                              [softproofOp](bool on) { softproofOp("paper_white", on); });
    m_gamut = viewToggle("view_gamut_warning", T("Gamut warning"), "data-warning",
                         QKeySequence(Qt::CTRL | Qt::SHIFT | Qt::Key_G),
                         [softproofOp](bool on) { softproofOp("gamut_warning", on); });

    m_unit = new KSelectAction(QIcon::fromTheme(QStringLiteral("measure")), T("Unit of measurement"), this);
    m_unit->setItems({T("Millimeters (mm)"), T("Inches (inch)")});
    ac->addAction(QStringLiteral("view_unit"), m_unit);
    connect(m_unit, &KSelectAction::indexTriggered, this, [this](int i) {
        m_bridge->action("SetViewState",
                         QJsonObject{{QStringLiteral("DisplayUnit"), i == 1 ? QStringLiteral("Inch") : QStringLiteral("Mm")}});
    });
    m_backdrop = new KSelectAction(QIcon::fromTheme(QStringLiteral("color-fill")), T("Workspace background"), this);
    m_backdrop->setItems({T("Dark gray (default)"), T("Medium gray"), T("Light gray"), T("White")});
    ac->addAction(QStringLiteral("view_backdrop"), m_backdrop);
    connect(m_backdrop, &KSelectAction::indexTriggered, this, [this](int i) {
        static const char* keys[] = {"DarkGray", "MediumGray", "LightGray", "White"};
        m_bridge->action("SetViewState",
                         QJsonObject{{QStringLiteral("CanvasBackdrop"), QString::fromLatin1(keys[std::clamp(i, 0, 3)])}});
    });

    auto* panels = new KActionMenu(QIcon::fromTheme(QStringLiteral("view-split-left-right")), T("Panels"), this);
    ac->addAction(QStringLiteral("view_panels"), panels);
    for (QDockWidget* dock : findChildren<QDockWidget*>()) {
        panels->addAction(dock->toggleViewAction());
    }

    // --- Image -----------------------------------------------------------------------
    auto imageAct = [this, ac](const char* name, const QString& text, const char* icon, auto handler) {
        QAction* a = ac->addAction(QString::fromLatin1(name), this, handler);
        a->setText(text);
        if (icon) {
            a->setIcon(QIcon::fromTheme(QString::fromLatin1(icon)));
        }
        m_imageActions.append(a);
        return a;
    };
    auto* fitGroup = new QActionGroup(this);
    m_fit = imageAct("image_fit", T("Fit image"), nullptr, [this] {
        imageAction("SetImageFit", QJsonObject{{QStringLiteral("fill"), false}}, true);
    });
    m_fit->setToolTip(T("Fit image (entire image visible in the slot, default)"));
    m_fill = imageAct("image_fill", T("Fill area"), nullptr, [this] {
        imageAction("SetImageFit", QJsonObject{{QStringLiteral("fill"), true}}, true);
    });
    m_fit->setIcon(imageActionIcon(ImageIconKind::Fit));
    m_fill->setIcon(imageActionIcon(ImageIconKind::Fill));
    m_fill->setToolTip(T("Fill area (fill the slot completely)"));
    for (QAction* a : {m_fit, m_fill}) {
        a->setCheckable(true);
        fitGroup->addAction(a);
    }
    m_crop = imageAct("image_crop", T("Crop image…"), "transform-crop",
                      [this] { openCrop(currentImageId()); });
    ac->setDefaultShortcut(m_crop, QKeySequence(Qt::Key_C));

    auto* align = new KActionMenu(QIcon::fromTheme(QStringLiteral("align-horizontal-center")),
                                  T("Position in the frame"), this);
    align->setPopupMode(QToolButton::InstantPopup);
    align->setToolTip(T("Where a fitted image sits when it does not fill the frame (e.g. at the top edge)."));
    ac->addAction(QStringLiteral("image_align"), align);
    m_alignMenu = align;
    m_imageActions.append(align);
    const char* axis[] = {"Start", "Center", "End"};
    const QString labels[] = {T("Top left"),    T("Top center"),    T("Top right"),
                              T("Center left"), T("Center"),        T("Center right"),
                              T("Bottom left"), T("Bottom center"), T("Bottom right")};
    auto* alignGroup = new QActionGroup(this);
    for (int row = 0; row < 3; ++row) {
        for (int col = 0; col < 3; ++col) {
            QAction* a = align->menu()->addAction(labels[row * 3 + col]);
            a->setCheckable(true);
            a->setData(QJsonObject{{QStringLiteral("horizontal"), QString::fromLatin1(axis[col])},
                                   {QStringLiteral("vertical"), QString::fromLatin1(axis[row])}}
                           .toVariantMap());
            alignGroup->addAction(a);
            m_alignActions.append(a);
            connect(a, &QAction::triggered, this, [this, a] {
                imageAction("SetImageAlign",
                            QJsonObject{{QStringLiteral("align"), QJsonObject::fromVariantMap(a->data().toMap())}}, true);
            });
        }
        if (row < 2) {
            align->menu()->addSeparator();
        }
    }

    imageAct("image_rotate_left", T("Rotate 90° left"), "object-rotate-left", [this] {
        imageAction("RotateImage", QJsonObject{{QStringLiteral("delta_deg"), -90}});
    })->setToolTip(T("Rotate 90° left (-90°)"));
    imageAct("image_rotate_right", T("Rotate 90° right"), "object-rotate-right", [this] {
        imageAction("RotateImage", QJsonObject{{QStringLiteral("delta_deg"), 90}});
    })->setToolTip(T("Rotate 90° right (+90°)"));
    imageAct("image_flip_h", T("Flip horizontally"), "object-flip-horizontal", [this] {
        imageAction("FlipImage", QJsonObject{{QStringLiteral("horizontal"), true}});
    });
    imageAct("image_flip_v", T("Flip vertically"), "object-flip-vertical", [this] {
        imageAction("FlipImage", QJsonObject{{QStringLiteral("horizontal"), false}});
    });
    m_removeFromSlot = imageAct("image_remove", T("Remove image from this slot"), nullptr, [this] {
        if (m_state.value(QStringLiteral("slot_selected")).toBool()) {
            m_bridge->exec("AssignImageToPageSlot",
                           QJsonObject{{QStringLiteral("page_index"), m_state.value(QStringLiteral("active_page"))},
                                       {QStringLiteral("slot_index"), m_state.value(QStringLiteral("active_slot"))},
                                       {QStringLiteral("image_id"), QJsonValue()}});
        }
    });
    m_removeFromSlot->setIcon(imageActionIcon(ImageIconKind::RemoveFromSlot));
    m_removeFromSlot->setToolTip(T("Remove image from this slot (stays in the pool)"));

    // Toolbar buttons with text only for the main file actions (KDE "text beside icons").
    for (const char* name : {"edit_undo", "edit_redo", "view_zoom_in", "view_zoom_out", "view_single", "view_all",
                             "view_softproof", "view_gamut_warning", "image_fit", "image_fill", "image_align",
                             "image_crop", "image_rotate_left", "image_rotate_right", "image_flip_h", "image_flip_v",
                             "image_remove"}) {
        if (QAction* a = ac->action(QString::fromLatin1(name))) {
            a->setPriority(QAction::LowPriority);
        }
    }

    // --- Settings --------------------------------------------------------------------
    m_displaySpace = new KSelectAction(QIcon::fromTheme(QStringLiteral("preferences-desktop-display-color")),
                                       T("Monitor color management (Wayland / KWin)"), this);
    m_displaySpace->setItems(
        {T("Automatic (Wayland / KWin)"), T("Display P3 (wide gamut)"), T("Adobe RGB (1998) (wide gamut)"), T("sRGB (standard)")});
    ac->addAction(QStringLiteral("settings_display_space"), m_displaySpace);
    connect(m_displaySpace, &KSelectAction::indexTriggered, this, [this](int i) {
        static const char* keys[] = {"AutoWayland", "DisplayP3", "AdobeRgb1998", "Srgb"};
        m_bridge->exec("SetDisplayColorSpace", QString::fromLatin1(keys[std::clamp(i, 0, 3)]));
    });
    m_displayStatus = new QAction(this);
    m_displayStatus->setEnabled(false);
    ac->addAction(QStringLiteral("settings_display_status"), m_displayStatus);

    QAction* calibrate = ac->addAction(QStringLiteral("settings_calibrate"), this, &MainWindow::calibrateScreen);
    calibrate->setText(T("Calibrate screen…"));
    calibrate->setIcon(QIcon::fromTheme(QStringLiteral("measure")));
    ac->addAction(QStringLiteral("settings_colorscheme"),
                  KColorSchemeMenu::createMenu(KColorSchemeManager::instance(), this));
    QAction* reset = ac->addAction(QStringLiteral("settings_reset"), this, &MainWindow::resetAllSettings);
    reset->setText(T("Reset all settings…"));
    reset->setIcon(QIcon::fromTheme(QStringLiteral("edit-reset")));

    // --- Help ------------------------------------------------------------------------
    setHelpMenuEnabled(false);
    QAction* guide = KStandardAction::helpContents(this, &MainWindow::openUserGuide, ac);
    guide->setText(T("User guide"));
    KStandardAction::aboutApp(this, &MainWindow::showAbout, ac);
    auto* helpMenu = new KHelpMenu(this, KAboutData::applicationData());
    KStandardAction::aboutKDE(helpMenu, &KHelpMenu::aboutKDE, ac);
}

// ------------------------------------------------------------------------------- canvas

QColorSpace MainWindow::desiredSurfaceSpace() const {
    QString mode = m_state.value(QStringLiteral("display_color_space")).toString();
    if (mode.isEmpty() || mode == QStringLiteral("AutoWayland")) {
        mode = m_probe.value(QStringLiteral("recommended_space")).toString(QStringLiteral("Srgb"));
    }
    return spaceForKey(mode);
}

void MainWindow::createCanvas() {
    m_surfaceMode = m_state.value(QStringLiteral("display_color_space")).toString();
    const QColorSpace space = desiredSurfaceSpace();
    // The sheet preview is rendered into the space the surface asks for; corrected below if
    // the compositor does not apply it.
    const QString key = keyForSpace(space);
    if (m_state.value(QStringLiteral("resolved_display_space")).toString() != key) {
        m_bridge->action("SetViewState", QJsonObject{{QStringLiteral("ResolvedDisplaySpace"), key}});
    }

    auto* layout = static_cast<QVBoxLayout*>(m_central->layout());
    if (m_container) {
        layout->removeWidget(m_container);
        m_container->deleteLater(); // also deletes the old canvas window
        m_container = nullptr;
    }
    m_canvas = new CanvasWindow(m_bridge, space);
    m_container = QWidget::createWindowContainer(m_canvas, m_central);
    m_container->setFocusPolicy(Qt::StrongFocus);
    m_container->setAcceptDrops(true);
    m_container->setMinimumSize(320, 240);
    // Depending on the platform, drags over the canvas arrive at its container widget or at the
    // canvas window itself: both end up in CanvasWindow::handleDragEvent.
    m_container->installEventFilter(this);
    m_canvas->setDragFallback(this);
    connect(m_canvas, &CanvasWindow::noticeClosed, this, [this] {
        m_noticeTimer.stop();
        m_noticeText.clear();
    });
    if (!m_noticeText.isEmpty()) {
        showNotice(m_noticeError, m_noticeText);
    }
    layout->addWidget(m_container, 1);

    connect(m_canvas, &CanvasWindow::zoomChanged, this, &MainWindow::refreshZoom);
    connect(m_canvas, &CanvasWindow::cropRequested, this, &MainWindow::openCrop);
    connect(m_canvas, &CanvasWindow::contextMenuRequested, this, &MainWindow::showCanvasContextMenu);
    connect(m_canvas, &CanvasWindow::keyForwarded, this, &MainWindow::forwardKey);
    connect(m_canvas, &CanvasWindow::dragRequested, this, &MainWindow::startCanvasDrag);
    connect(m_canvas, &CanvasWindow::filesDropped, this, &MainWindow::filesDropped);
    connect(m_canvas, &CanvasWindow::surfaceColorSpaceKnown, this, &MainWindow::onSurfaceColorSpace);
    connect(m_canvas, &QWindow::screenChanged, this, [this](QScreen*) { updateScreenScale(); });
    m_canvas->setUiPalette(palette());
    updateScreenScale();
    m_canvas->refreshFromModel();
}

void MainWindow::onSurfaceColorSpace(const QColorSpace& applied) {
    QString key = keyForSpace(applied);
    // Without wp_color_manager_v1 (or without parametric image descriptions for this gamut)
    // the compositor treats the surface as sRGB, whatever the window asked for.
    const bool cm = m_probe.value(QStringLiteral("protocol_supported")).toBool() &&
                    m_probe.value(QStringLiteral("parametric_supported")).toBool();
    if (!cm || (key == QStringLiteral("DisplayP3") && !m_probe.value(QStringLiteral("supports_display_p3")).toBool()) ||
        (key == QStringLiteral("AdobeRgb1998") && !m_probe.value(QStringLiteral("supports_adobe_rgb")).toBool())) {
        key = QStringLiteral("Srgb");
    }
    if (m_state.value(QStringLiteral("resolved_display_space")).toString() != key) {
        m_bridge->action("SetViewState", QJsonObject{{QStringLiteral("ResolvedDisplaySpace"), key}});
    }
    refresh();
}

void MainWindow::updateScreenScale() {
    if (!m_canvas) {
        return;
    }
    QScreen* screen = m_canvas->screen() ? m_canvas->screen() : QGuiApplication::primaryScreen();
    const double dpr = screen ? screen->devicePixelRatio() : 1.0;
    double ppm = kNominalPxPerMm;
    const QJsonValue cal = m_state.value(QStringLiteral("screen_pixels_per_mm"));
    if (cal.isDouble() && cal.toDouble() > 0.5) {
        ppm = cal.toDouble() / std::max(0.25, dpr); // stored in physical pixels per mm
    } else if (screen && screen->physicalSize().width() > 10.0) {
        ppm = screen->geometry().width() / screen->physicalSize().width();
    }
    m_canvas->setPixelsPerMm(ppm);
}

void MainWindow::applyContainerTitles() {
    // Titles of our own menus and toolbars: the .rc file is not translated. "&" marks the
    // menu's Alt key; it must not clash with File, Edit, View, Settings and Help.
    if (auto* m = qobject_cast<QMenu*>(guiFactory()->container(QStringLiteral("sheet"), this))) {
        m->setTitle(T("Shee&t"));
    }
    if (auto* m = qobject_cast<QMenu*>(guiFactory()->container(QStringLiteral("image"), this))) {
        m->setTitle(T("&Image"));
    }
    if (QWidget* tb = guiFactory()->container(QStringLiteral("mainToolBar"), this)) {
        tb->setWindowTitle(T("Main toolbar"));
    }
    if (QWidget* tb = guiFactory()->container(QStringLiteral("imageToolBar"), this)) {
        tb->setWindowTitle(T("Image toolbar"));
    }
}

void MainWindow::saveNewToolbarConfig() {
    // "Configure Toolbars…" rebuilds the containers from the .rc file (English titles).
    KXmlGuiWindow::saveNewToolbarConfig();
    applyContainerTitles();
}

// ------------------------------------------------------------------------------- refresh

void MainWindow::refresh() {
    // A change made while refreshing (e.g. createCanvas() reporting the resolved display
    // space) would refresh again from inside; do that afterwards instead.
    if (m_refreshing) {
        m_refreshAgain = true;
        return;
    }
    const QScopedValueRollback refreshing(m_refreshing, true);
    m_refreshAgain = false;
    m_state = m_bridge->queryObject("state");

    // A new monitor mode needs a new surface (its colour space is fixed at creation).
    if (m_canvas && m_state.value(QStringLiteral("display_color_space")).toString() != m_surfaceMode) {
        createCanvas();
    } else if (m_canvas) {
        m_canvas->refreshFromModel();
    }

    const bool overview = m_state.value(QStringLiteral("overview")).toBool();
    const int pageCount = m_state.value(QStringLiteral("page_count")).toInt();
    const int page = m_state.value(QStringLiteral("active_page")).toInt();
    m_undo->setEnabled(m_state.value(QStringLiteral("can_undo")).toBool());
    m_redo->setEnabled(m_state.value(QStringLiteral("can_redo")).toBool());
    m_single->setChecked(!overview);
    m_all->setChecked(overview);
    m_all->setText(Tf("All sheets ({count})", {{"count", QString::number(pageCount)}}));
    m_removeSheet->setEnabled(pageCount > 1);
    m_distribute->setEnabled(m_state.value(QStringLiteral("image_count")).toInt() > 0);
    m_guides->setChecked(m_state.value(QStringLiteral("show_slot_guides")).toBool());
    m_rulers->setChecked(m_state.value(QStringLiteral("show_rulers")).toBool());
    const QJsonObject sp = m_state.value(QStringLiteral("softproof")).toObject();
    m_softproof->setChecked(sp.value(QStringLiteral("enabled")).toBool());
    m_paperWhite->setChecked(sp.value(QStringLiteral("simulate_paper_white")).toBool());
    m_gamut->setChecked(sp.value(QStringLiteral("gamut_warning")).toBool());
    m_paperWhite->setEnabled(m_softproof->isChecked());
    m_gamut->setEnabled(m_softproof->isChecked());
    m_unit->setCurrentItem(m_state.value(QStringLiteral("display_unit")).toString() == QStringLiteral("Inch") ? 1 : 0);
    const QString backdrop = m_state.value(QStringLiteral("canvas_backdrop")).toString();
    const QStringList backdrops = {QStringLiteral("DarkGray"), QStringLiteral("MediumGray"),
                                   QStringLiteral("LightGray"), QStringLiteral("White")};
    m_backdrop->setCurrentItem(std::max(0, static_cast<int>(backdrops.indexOf(backdrop))));
    const QStringList modes = {QStringLiteral("AutoWayland"), QStringLiteral("DisplayP3"),
                               QStringLiteral("AdobeRgb1998"), QStringLiteral("Srgb")};
    m_displaySpace->setCurrentItem(
        std::max(0, static_cast<int>(modes.indexOf(m_state.value(QStringLiteral("display_color_space")).toString()))));

    // Monitor detection (as the egui settings menu shows it).
    const QString resolved = m_state.value(QStringLiteral("resolved_display_space")).toString();
    QString detected;
    if (m_probe.value(QStringLiteral("protocol_supported")).toBool()) {
        const QString gamut = m_probe.value(QStringLiteral("detected_gamut")).toString();
        if (gamut == QStringLiteral("Adobe RGB (1998)")) {
            detected = T("Adobe RGB monitor detected");
        } else if (gamut == QStringLiteral("Display P3") || gamut == QStringLiteral("BT.2020")) {
            detected = T("Wide gamut (Display P3) detected");
        } else if (gamut == QStringLiteral("sRGB")) {
            detected = T("Standard sRGB detected");
        } else {
            detected = T("wp_color_manager_v1 active");
        }
    } else {
        detected = T("sRGB (standard surface)");
    }
    m_displayStatus->setText(QStringLiteral("%1 → %2").arg(detected, spaceName(resolved)));
    m_spaceLabel->setText(Tf("Canvas: {space}", {{"space", spaceName(resolved)}}));

    // Image actions follow the selection.
    const quint64 image = currentImageId();
    const bool slotImage = m_state.value(QStringLiteral("slot_selected")).toBool() &&
                           m_state.value(QStringLiteral("active_slot_image")).isDouble();
    for (QAction* a : std::as_const(m_imageActions)) {
        a->setEnabled(image != 0);
    }
    for (QAction* a : {m_fit, m_fill, m_alignMenu, m_removeFromSlot}) {
        a->setEnabled(slotImage);
    }
    m_delete->setEnabled(m_state.value(QStringLiteral("slot_selected")).toBool() ||
                         m_state.value(QStringLiteral("pool_selected")).toBool());
    if (image != 0) {
        const QJsonObject crop = poolEntry(image).value(QStringLiteral("crop")).toObject();
        const bool fill = crop.value(QStringLiteral("fill_slot")).toBool();
        m_fit->setChecked(!fill);
        m_fill->setChecked(fill);
        const QJsonObject al = crop.value(QStringLiteral("align")).toObject();
        for (QAction* a : std::as_const(m_alignActions)) {
            const QVariantMap d = a->data().toMap();
            a->setChecked(d.value(QStringLiteral("horizontal")).toString() ==
                              al.value(QStringLiteral("horizontal")).toString(QStringLiteral("Center")) &&
                          d.value(QStringLiteral("vertical")).toString() ==
                              al.value(QStringLiteral("vertical")).toString(QStringLiteral("Center")));
            a->setEnabled(!fill);
        }
    }

    // Dock title with the sheet, layout warning in the status bar.
    m_layoutDock->setWindowTitle(Tf("Sheet layout ({page}/{total})",
                                    {{"page", QString::number(page + 1)}, {"total", QString::number(pageCount)}}));
    const QJsonArray warnings =
        m_bridge->queryObject("solved", QJsonObject{{QStringLiteral("page"), page}}).value(QStringLiteral("warnings")).toArray();
    if (warnings.isEmpty()) {
        m_warning->clear();
        m_warning->setToolTip(QString());
    } else {
        const QString w = warnings.first().toString();
        const bool error = w.startsWith(QStringLiteral("ERROR")) || w.startsWith(QStringLiteral("FEHLER"));
        m_warning->setText(w);
        m_warning->setToolTip(w);
        // Colours of the KDE scheme, readable on light and dark schemes alike.
        const KColorScheme scheme(QPalette::Active, KColorScheme::Window);
        QPalette pal = m_warning->palette();
        pal.setColor(QPalette::WindowText,
                     scheme.foreground(error ? KColorScheme::NegativeText : KColorScheme::NeutralText).color());
        m_warning->setPalette(pal);
    }
    updateScreenScale();
    refreshZoom();
    if (m_refreshAgain) {
        QTimer::singleShot(0, this, &MainWindow::refresh);
    }
}

void MainWindow::refreshZoom() {
    if (!m_canvas) {
        return;
    }
    const bool overview = m_state.value(QStringLiteral("overview")).toBool();
    m_zoomLabel->setText(overview ? QString() : m_canvas->zoomLabel());
    m_zoomLabel->setToolTip(m_canvas->isFit() ? T("The sheet fits the window (Ctrl+0)") : T("actual size"));
    m_zoomCombo->setEnabled(!overview);
    const QSignalBlocker block(m_zoomCombo);
    if (m_canvas->isFit()) {
        m_zoomCombo->setCurrentIndex(0);
        m_zoomCombo->setItemText(0, m_canvas->zoomLabel());
    } else {
        m_zoomCombo->setItemText(0, T("Fit"));
        const double z = m_canvas->realFactor();
        int best = -1;
        for (int i = 1; i < m_zoomCombo->count(); ++i) {
            if (std::abs(m_zoomCombo->itemData(i).toDouble() - z) < 0.005) {
                best = i;
            }
        }
        if (best >= 0) {
            m_zoomCombo->setCurrentIndex(best);
        } else {
            m_zoomCombo->setCurrentIndex(-1);
            m_zoomCombo->setPlaceholderText(m_canvas->zoomLabel());
        }
    }
}

void MainWindow::showNotice(bool error, const QString& text) {
    m_noticeError = error;
    m_noticeText = text;
    const KColorScheme scheme(QPalette::Active, KColorScheme::Window);
    const QColor accent = error ? scheme.foreground(KColorScheme::NegativeText).color()
                                : palette().color(QPalette::Highlight);
    if (m_canvas) {
        m_canvas->showNotice(error, text, accent);
    }
    if (error) {
        m_noticeTimer.stop();
    } else {
        m_noticeTimer.start(6000);
    }
}

// ------------------------------------------------------------------------------- images

quint64 MainWindow::currentImageId() const {
    if (m_state.value(QStringLiteral("slot_selected")).toBool()) {
        const QJsonValue id = m_state.value(QStringLiteral("active_slot_image"));
        if (id.isDouble()) {
            return static_cast<quint64>(id.toDouble());
        }
    }
    if (m_state.value(QStringLiteral("pool_selected")).toBool()) {
        for (const QJsonValue& v : m_bridge->queryArray("pool")) {
            if (v.toObject().value(QStringLiteral("selected")).toBool()) {
                return static_cast<quint64>(v.toObject().value(QStringLiteral("id")).toDouble());
            }
        }
    }
    return 0;
}

QJsonObject MainWindow::poolEntry(quint64 id) const {
    for (const QJsonValue& v : m_bridge->queryArray("pool")) {
        if (static_cast<quint64>(v.toObject().value(QStringLiteral("id")).toDouble()) == id) {
            return v.toObject();
        }
    }
    return {};
}

void MainWindow::imageAction(const char* name, QJsonObject args, bool needsSlot) {
    if (needsSlot && !m_state.value(QStringLiteral("slot_selected")).toBool()) {
        return;
    }
    const quint64 id = currentImageId();
    if (id == 0) {
        return;
    }
    args.insert(QStringLiteral("image_id"), static_cast<qint64>(id));
    m_bridge->action(name, args);
}

void MainWindow::openCrop(quint64 imageId) {
    if (imageId == 0) {
        return;
    }
    CropDialog dlg(m_bridge, imageId, this);
    dlg.exec();
}

void MainWindow::openTemplateStudio(bool editCurrent) {
    m_bridge->action("Studio", editCurrent ? QStringLiteral("OpenCurrent") : QStringLiteral("OpenNew"));
    TemplateStudioDialog dlg(m_bridge, this);
    dlg.exec();
}

// ------------------------------------------------------------------------------- import

std::optional<QStringList> MainWindow::expandPaths(const QStringList& paths) {
    QStringList files;
    int folderImages = 0;
    for (const QString& path : paths) {
        if (QFileInfo(path).isDir()) {
            const QJsonArray found =
                m_bridge->queryArray("scan_folder", QJsonObject{{QStringLiteral("path"), path}});
            if (found.isEmpty()) {
                showNotice(false, Tf("No supported image files found in '{folder}'.", {{"folder", path}}));
            }
            for (const QJsonValue& v : found) {
                files.append(v.toString());
            }
            folderImages += static_cast<int>(found.size());
        } else {
            files.append(path);
        }
    }
    if (folderImages > kLargeFolder) {
        const auto answer = KMessageBox::questionTwoActions(
            this, T("Import a large folder into the image pool?"), T("Add folder…"),
            KGuiItem(Tf("Yes, import {count} images", {{"count", QString::number(folderImages)}}),
                     QStringLiteral("folder-open")),
            KStandardGuiItem::cancel());
        if (answer != KMessageBox::PrimaryAction) {
            return std::nullopt;
        }
    }
    return files;
}

void MainWindow::importPaths(const QStringList& paths) {
    const auto files = expandPaths(paths);
    if (!files || files->isEmpty()) {
        return;
    }
    startImport(*files, QJsonValue());
}

void MainWindow::startImport(const QStringList& files, const QJsonValue& place) {
    // Decoding runs on a thread in the core; the images appear one by one.
    QJsonObject args{{QStringLiteral("paths"), QJsonArray::fromStringList(files)}};
    if (place.isObject()) {
        args.insert(QStringLiteral("place"), place);
    }
    const QJsonObject started = m_bridge->startJob("job.import", args);
    if (started.value(QStringLiteral("ok")).toBool()) {
        m_importJobs.append(static_cast<quint64>(started.value(QStringLiteral("id")).toDouble()));
        updateImportProgress(QJsonObject());
    }
}

void MainWindow::updateImportProgress(const QJsonObject& status) {
    if (status.contains(QStringLiteral("id"))) {
        const quint64 id = static_cast<quint64>(status.value(QStringLiteral("id")).toDouble());
        if (!m_importJobs.contains(id)) {
            return;
        }
        if (!status.value(QStringLiteral("running")).toBool()) {
            m_importJobs.removeAll(id);
        } else {
            m_importBar->setValue(static_cast<int>(std::lround(status.value(QStringLiteral("fraction")).toDouble() * 1000.0)));
            m_importBar->setFormat(Tf("Importing: {progress}", {{"progress", status.value(QStringLiteral("text")).toString()}}));
        }
    } else if (!m_importJobs.isEmpty()) {
        m_importBar->setValue(0);
        m_importBar->setFormat(T("Importing…"));
    }
    m_importBar->setVisible(!m_importJobs.isEmpty());
    m_importCancel->setVisible(!m_importJobs.isEmpty());
}

void MainWindow::filesDropped(const QStringList& paths, int page, int slot) {
    const auto files = expandPaths(paths);
    if (!files || files->isEmpty()) {
        return;
    }
    if (page < 0) {
        // The "new sheet" card: a new sheet, the images from there on.
        m_bridge->exec("AddPage", QJsonObject{{QStringLiteral("initial_image_id"), QJsonValue()}});
        page = m_bridge->queryObject("state").value(QStringLiteral("active_page")).toInt();
        slot = -1;
    } else if (page != m_state.value(QStringLiteral("active_page")).toInt()) {
        m_bridge->exec("SelectPage", QJsonObject{{QStringLiteral("page_index"), page}});
    }
    startImport(*files, QJsonObject{{QStringLiteral("start_page"), page},
                                    {QStringLiteral("target_slot"),
                                     slot >= 0 ? QJsonValue(QJsonArray{page, slot}) : QJsonValue()}});
}

void MainWindow::addImages() {
    const QString start = QStandardPaths::writableLocation(QStandardPaths::PicturesLocation);
    const QStringList files = QFileDialog::getOpenFileNames(
        this, T("Add images…"), start,
        T("Images") + QStringLiteral(" (*.tif *.tiff *.png *.jpg *.jpeg *.TIF *.TIFF *.PNG *.JPG *.JPEG);;") +
            T("All files") + QStringLiteral(" (*)"));
    if (!files.isEmpty()) {
        importPaths(files);
    }
}

void MainWindow::addFolder() {
    const QString dir = QFileDialog::getExistingDirectory(
        this, T("Add folder…"), QStandardPaths::writableLocation(QStandardPaths::PicturesLocation));
    if (!dir.isEmpty()) {
        importPaths({dir});
    }
}

void MainWindow::dragEnterEvent(QDragEnterEvent* event) {
    if (!localPathsFromMime(event->mimeData()).isEmpty()) {
        event->acceptProposedAction();
    }
}

void MainWindow::dropEvent(QDropEvent* event) {
    const QStringList paths = localPathsFromMime(event->mimeData());
    if (!paths.isEmpty()) {
        event->acceptProposedAction();
        importPaths(paths);
    }
}

// ------------------------------------------------------------------------------- canvas UI

void MainWindow::startCanvasDrag(const QJsonObject& payload) {
    auto* drag = new QDrag(m_container);
    drag->setMimeData(payloadMimeData(payload));
    quint64 id = 0;
    if (payload.contains(QStringLiteral("PoolImage"))) {
        id = static_cast<quint64>(payload.value(QStringLiteral("PoolImage")).toDouble());
    } else if (payload.contains(QStringLiteral("PageSlot"))) {
        id = static_cast<quint64>(
            payload.value(QStringLiteral("PageSlot")).toObject().value(QStringLiteral("image_id")).toDouble());
    }
    if (id != 0) {
        const QImage thumb = m_bridge->imageThumbnail(id, 96, 96);
        if (!thumb.isNull()) {
            drag->setPixmap(QPixmap::fromImage(thumb));
        }
    }
    drag->exec(Qt::MoveAction | Qt::CopyAction, Qt::MoveAction);
    if (m_canvas) {
        m_canvas->setDropHover(QString(), QPointF());
    }
}

void MainWindow::showCanvasContextMenu(const QJsonObject& context, int page, const QPoint& globalPos) {
    QMenu menu(this);
    if (context.isEmpty()) {
        if (page < 0) {
            return;
        }
        SheetsDock::fillPageMenu(&menu, m_bridge, page);
        menu.exec(globalPos);
        return;
    }
    const int pageIndex = context.value(QStringLiteral("page_index")).toInt();
    const int slotIndex = context.value(QStringLiteral("slot_index")).toInt();
    const QJsonValue imageValue = context.value(QStringLiteral("image_id"));

    if (!imageValue.isDouble()) {
        const QString name = context.value(QStringLiteral("pool_image_name")).toString();
        if (name.isEmpty()) {
            menu.addAction(T("The image pool is empty."))->setEnabled(false);
        } else {
            const QJsonValue poolId = context.value(QStringLiteral("pool_image_id"));
            menu.addAction(QIcon::fromTheme(QStringLiteral("insert-image")),
                           Tf("Place '{name}' here", {{"name", name}}), this, [=, this] {
                               m_bridge->exec("AssignImageToPageSlot",
                                              QJsonObject{{QStringLiteral("page_index"), pageIndex},
                                                          {QStringLiteral("slot_index"), slotIndex},
                                                          {QStringLiteral("image_id"), poolId}});
                           });
        }
        menu.exec(globalPos);
        return;
    }

    const qint64 imageId = static_cast<qint64>(imageValue.toDouble());
    const QString layout = context.value(QStringLiteral("layout")).toString();
    const bool gang = layout == QStringLiteral("gang");
    if (gang || layout == QStringLiteral("standard")) {
        const QJsonObject size = context.value(QStringLiteral("size_mm")).toObject();
        const double w = size.value(QStringLiteral("width_mm")).toDouble();
        const double h = size.value(QStringLiteral("height_mm")).toDouble();
        auto setSize = [=, this](double width, double height, bool orient, bool all) {
            m_bridge->action("SetSlotSize", QJsonObject{{QStringLiteral("page_index"), pageIndex},
                                                        {QStringLiteral("slot_index"), all ? QJsonValue() : QJsonValue(slotIndex)},
                                                        {QStringLiteral("width_mm"), width},
                                                        {QStringLiteral("height_mm"), height},
                                                        {QStringLiteral("orient_to_image"), orient}});
        };
        auto matches = [w, h](double pw, double ph) {
            return (std::abs(w - pw) < 0.6 && std::abs(h - ph) < 0.6) ||
                   (std::abs(w - ph) < 0.6 && std::abs(h - pw) < 0.6);
        };
        // A fixed frame (standard sheet, sizing "Frame") is sized as a frame; the image sits inside.
        const bool frame = context.value(QStringLiteral("frame")).toBool();
        const QString rw = QString::number(qRound(w));
        const QString rh = QString::number(qRound(h));
        QMenu* sizeMenu = menu.addMenu(QIcon::fromTheme(QStringLiteral("transform-scale")),
                                       frame ? Tf("Frame size ({width} × {height} mm)", {{"width", rw}, {"height", rh}})
                                             : Tf("Image size ({width} × {height} mm)", {{"width", rw}, {"height", rh}}));
        sizeMenu->addAction(QIcon::fromTheme(QStringLiteral("document-edit")), T("Custom size…"), this, [=, this] {
            FrameSizeDialog dlg(m_bridge, context, this);
            dlg.exec();
        });
        if (!frame) {
            QAction* lock = sizeMenu->addAction(T("Lock aspect ratio"));
            lock->setCheckable(true);
            lock->setChecked(context.value(QStringLiteral("keep_aspect")).toBool());
            connect(lock, &QAction::toggled, this, [=, this](bool on) {
                m_bridge->action("SetKeepAspect",
                                 QJsonObject{{QStringLiteral("page_index"), pageIndex}, {QStringLiteral("keep"), on}});
            });
        }
        const QJsonArray original = context.value(QStringLiteral("original")).toArray();
        if (original.size() == 2) {
            const QJsonObject o = original.at(0).toObject();
            const double ow = o.value(QStringLiteral("width_mm")).toDouble();
            const double oh = o.value(QStringLiteral("height_mm")).toDouble();
            QAction* orig = sizeMenu->addAction(
                Tf("Original size ({width} × {height} mm, {dpi} dpi)",
                   {{"width", fmtNum(ow, 1)}, {"height", fmtNum(oh, 1)}, {"dpi", QString::number(qRound(original.at(1).toDouble()))}}),
                this, [=] { setSize(ow, oh, false, false); });
            orig->setCheckable(true);
            orig->setChecked(matches(ow, oh));
        }
        sizeMenu->addSection(T("Standard photo sizes (auto portrait/landscape):"));
        const QJsonArray groups = m_bridge->queryArray("photo_presets");
        for (int g = 0; g < groups.size(); ++g) {
            if (g > 0) {
                sizeMenu->addSeparator();
            }
            for (const QJsonValue& pv : groups.at(g).toArray()) {
                const QJsonObject preset = pv.toObject();
                const double pw = preset.value(QStringLiteral("width_mm")).toDouble();
                const double ph = preset.value(QStringLiteral("height_mm")).toDouble();
                QAction* a = sizeMenu->addAction(preset.value(QStringLiteral("label")).toString(), this,
                                                 [=] { setSize(pw, ph, true, false); });
                a->setCheckable(true);
                a->setChecked(matches(pw, ph));
            }
        }
        if (gang) {
            sizeMenu->addSeparator();
            sizeMenu->addAction(QIcon::fromTheme(QStringLiteral("edit-select-all")),
                                T("Apply size to all images on the sheet"), this, [=] { setSize(w, h, true, true); });
            menu.addAction(QIcon::fromTheme(QStringLiteral("list-add")), T("Add image to the gang sheet again"), this,
                           [=, this] {
                               m_bridge->exec("PlacePoolImageOnSheet",
                                              QJsonObject{{QStringLiteral("image_id"), imageId},
                                                          {QStringLiteral("page_index"), pageIndex},
                                                          {QStringLiteral("slot_index"), QJsonValue()}});
                           });
        }
        menu.addSeparator();
    }
    // The context event selected the frame: the image actions now apply to it.
    refresh();
    for (QAction* a : {m_fit, m_fill, m_alignMenu}) {
        menu.addAction(a);
    }
    menu.addSeparator();
    for (const char* name : {"image_crop", "image_rotate_left", "image_rotate_right", "image_flip_h", "image_flip_v"}) {
        menu.addAction(actionCollection()->action(QString::fromLatin1(name)));
    }
    menu.addSeparator();
    menu.addAction(m_removeFromSlot);
    menu.exec(globalPos);
}

void MainWindow::forwardKey(QKeyEvent* event) {
    // The canvas is a window of its own: shortcuts of this window do not reach it by
    // themselves, so look them up in the action collection.
    const int key = event->key();
    if (key == Qt::Key_Control || key == Qt::Key_Shift || key == Qt::Key_Alt || key == Qt::Key_Meta) {
        return;
    }
    const Qt::KeyboardModifiers mods = event->modifiers() & ~Qt::KeypadModifier;
    auto trigger = [this, event](const QKeySequence& seq) {
        for (QAction* a : actionCollection()->actions()) {
            if (a->isEnabled() && a->shortcuts().contains(seq)) {
                a->trigger();
                event->accept();
                return true;
            }
        }
        return false;
    };
    if (trigger(QKeySequence(QKeyCombination(mods, Qt::Key(key))))) {
        return;
    }
    // Symbols typed with Shift (e.g. "+" as Shift+= on US layouts) arrive with the Shift
    // modifier, while the shortcut is written without it ("Ctrl++"). Qt's own shortcut map
    // tries both as well; letters and special keys keep Shift as typed.
    const bool symbol = key >= Qt::Key_Exclam && key <= Qt::Key_AsciiTilde && !(key >= Qt::Key_A && key <= Qt::Key_Z) &&
                        !(key >= Qt::Key_0 && key <= Qt::Key_9);
    if (symbol && (mods & Qt::ShiftModifier)) {
        trigger(QKeySequence(QKeyCombination(mods & ~Qt::ShiftModifier, Qt::Key(key))));
    }
}

bool MainWindow::eventFilter(QObject* watched, QEvent* event) {
    if (watched == m_container && m_canvas) {
        switch (event->type()) {
        case QEvent::DragEnter:
        case QEvent::DragMove:
        case QEvent::DragLeave:
        case QEvent::Drop:
            return m_canvas->handleDragEvent(event, false);
        default:
            break;
        }
    }
    if (event->type() == QEvent::ApplicationPaletteChange && m_canvas) {
        m_canvas->setUiPalette(QApplication::palette());
    }
    return KXmlGuiWindow::eventFilter(watched, event);
}

bool MainWindow::event(QEvent* event) {
    // On Wayland a dragged dock reaches this window through two surfaces: its own and the
    // canvas (forwarded by CanvasWindow). Passing from one to the other sends a leave followed
    // by an enter; QMainWindow takes the leave as "dragged away" and closes the drop gap, which
    // moves the canvas edge under the pointer again and makes the gap flicker. A leave is
    // therefore only passed on when no drag event follows shortly.
    switch (event->type()) {
    case QEvent::DragLeave:
        if (m_dragLeaveDelay) {
            m_dragLeaveDelay->start();
            return true;
        }
        break;
    case QEvent::DragEnter:
    case QEvent::DragMove:
    case QEvent::Drop:
        if (m_dragLeaveDelay) {
            m_dragLeaveDelay->stop();
        }
        break;
    default:
        break;
    }
    return KXmlGuiWindow::event(event);
}

void MainWindow::closeEvent(QCloseEvent* event) {
    if (m_bridge->hasJobs()) {
        const auto answer = KMessageBox::questionTwoActions(
            this, T("A print, export or import is still running. Cancel it and quit?"), T("Quit"),
            KGuiItem(T("Cancel and quit"), QStringLiteral("application-exit")),
            KGuiItem(T("Keep running"), QStringLiteral("media-playback-start")));
        if (answer != KMessageBox::PrimaryAction) {
            event->ignore();
            return;
        }
        // A sheet already handed to CUPS stays in the printer queue.
        m_bridge->cancelJobsAndWait(10000);
    }
    m_bridge->query("save_settings");
    KXmlGuiWindow::closeEvent(event);
}

// ------------------------------------------------------------------------------- dialogs

void MainWindow::saveSnapshot(const QString& dir) {
    grab().save(dir + QStringLiteral("/window.png"));
    if (m_canvas && m_container) {
        m_canvas->requestSnapshot(dir + QStringLiteral("/canvas.png"));
        // Where canvas.png belongs in window.png (the GL canvas is missing from grab()).
        QFile pos(dir + QStringLiteral("/canvas-pos.txt"));
        if (pos.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
            const QPoint at = m_container->mapTo(this, QPoint(0, 0));
            pos.write(QStringLiteral("+%1+%2\n").arg(at.x()).arg(at.y()).toUtf8());
        }
    }
}

void MainWindow::openUserGuide() {
    const QString target = m_bridge->query("user_guide").toString();
    if (target.isEmpty()) {
        return;
    }
    const QUrl url = target.contains(QStringLiteral("://")) ? QUrl(target) : QUrl::fromLocalFile(target);
    QDesktopServices::openUrl(url);
}

void MainWindow::showAbout() {
    KAboutApplicationDialog dlg(KAboutData::applicationData(), this);
    dlg.exec();
}

void MainWindow::resetAllSettings() {
    const auto answer = KMessageBox::warningContinueCancel(
        this, T("Reset all settings to their defaults? The images in the pool and the sheets stay."),
        T("Reset all settings"), KStandardGuiItem::reset());
    if (answer == KMessageBox::Continue) {
        m_bridge->exec(QJsonValue(QStringLiteral("ResetToDefaults")));
    }
}

void MainWindow::calibrateScreen() {
    QScreen* screen = m_canvas && m_canvas->screen() ? m_canvas->screen() : this->screen();
    const double dpr = screen ? screen->devicePixelRatio() : 1.0;
    QDialog dlg(this);
    dlg.setWindowTitle(T("Calibrate screen"));
    auto* layout = new QVBoxLayout(&dlg);
    auto* intro = new QLabel(
        T("Hold a ruler against the screen and measure the bar below. With a correct calibration it is exactly 100 mm long, and 100 % zoom shows the paper in its real size."),
        &dlg);
    intro->setWordWrap(true);
    layout->addWidget(intro);

    const QJsonValue cal = m_state.value(QStringLiteral("screen_pixels_per_mm"));
    double ppm = kNominalPxPerMm;
    QString detected = T("The monitor reports no size (nominal 96 dpi)");
    if (screen && screen->physicalSize().width() > 10.0) {
        const double phys = screen->geometry().width() / screen->physicalSize().width();
        ppm = phys;
        detected = Tf("Monitor: {name}, {w} × {h} mm ({dpi} dpi)",
                      {{"name", screen->model().isEmpty() ? screen->name() : screen->model()},
                       {"w", QString::number(qRound(screen->physicalSize().width()))},
                       {"h", QString::number(qRound(screen->physicalSize().height()))},
                       {"dpi", QString::number(qRound(phys * dpr * 25.4))}});
    }
    if (cal.isDouble() && cal.toDouble() > 0.5) {
        ppm = cal.toDouble() / dpr;
    }
    auto* bar = new CalibrationBar(ppm, &dlg);
    layout->addWidget(bar);

    auto* row = new QHBoxLayout();
    row->addWidget(new QLabel(T("Measured length:"), &dlg));
    auto* measured = new QDoubleSpinBox(&dlg);
    measured->setRange(20.0, 400.0);
    measured->setDecimals(1);
    measured->setSingleStep(0.5);
    measured->setSuffix(QStringLiteral(" mm"));
    measured->setValue(100.0);
    row->addWidget(measured);
    auto* apply = new QPushButton(T("Apply"), &dlg);
    auto* reset = new QPushButton(T("Reset"), &dlg);
    reset->setToolTip(T("Back to the size reported by the monitor"));
    reset->setEnabled(cal.isDouble());
    row->addWidget(apply);
    row->addWidget(reset);
    row->addStretch(1);
    layout->addLayout(row);
    auto* info = new QLabel(detected, &dlg);
    info->setEnabled(false);
    layout->addWidget(info);
    if (cal.isDouble()) {
        auto* hand = new QLabel(Tf("Calibrated by hand: {dpi} dpi", {{"dpi", QString::number(qRound(cal.toDouble() * 25.4))}}), &dlg);
        hand->setEnabled(false);
        layout->addWidget(hand);
    }
    auto* buttons = new QDialogButtonBox(QDialogButtonBox::Close, &dlg);
    connect(buttons, &QDialogButtonBox::rejected, &dlg, &QDialog::reject);
    layout->addWidget(buttons);

    connect(apply, &QPushButton::clicked, &dlg, [&] {
        if (measured->value() > 1.0) {
            const double physical = bar->barLength() * dpr / measured->value();
            m_bridge->op("set_screen_pixels_per_mm", QJsonObject{{QStringLiteral("value"), physical}});
            dlg.accept();
        }
    });
    connect(reset, &QPushButton::clicked, &dlg, [&] {
        m_bridge->op("set_screen_pixels_per_mm", QJsonObject{{QStringLiteral("value"), QJsonValue()}});
        dlg.accept();
    });
    dlg.exec();
}

} // namespace lumaprint
