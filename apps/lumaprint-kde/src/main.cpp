// lumaprint-kde: the native KDE / Qt Widgets shell of LumaPrint. The document model, the
// commands and the rendering live in Rust (lumaprint-ffi); this program is the GUI.
#include "Bridge.h"
#include "MainWindow.h"

#include "lumaprint_ffi.h"

#include <KAboutData>
#include <KLocalizedString>

#include <QApplication>
#include <QCommandLineParser>
#include <QDir>
#include <QFileInfo>
#include <QIcon>
#include <QSurfaceFormat>
#include <QDropEvent>
#include <QLoggingCategory>
#include <QMimeData>
#include <QMouseEvent>
#include <QTimer>

Q_LOGGING_CATEGORY(lcDnd, "lumaprint.dnd", QtWarningMsg)

namespace {
/// Developer aid: logs every drag and drop event and the mouse presses before it
/// (QT_LOGGING_RULES="lumaprint.dnd.debug=true").
class DndLogger : public QObject {
public:
    using QObject::QObject;

protected:
    bool eventFilter(QObject* watched, QEvent* event) override {
        const auto t = event->type();
        if (t == QEvent::DragEnter || t == QEvent::DragMove || t == QEvent::Drop) {
            const auto* de = static_cast<QDropEvent*>(event);
            if (t != QEvent::DragMove || ++m_moves % 20 == 1) {
                qCDebug(lcDnd) << t << watched->metaObject()->className() << watched->objectName()
                               << de->position() << de->mimeData()->formats() << "proposed"
                               << de->proposedAction();
            }
        } else if (t == QEvent::DragLeave) {
            qCDebug(lcDnd) << t << watched->metaObject()->className() << watched->objectName();
        } else if (t == QEvent::MouseButtonPress || t == QEvent::MouseButtonRelease) {
            if (watched->isWidgetType() || watched->inherits("QWindow")) {
                qCDebug(lcDnd) << t << watched->metaObject()->className() << watched->objectName()
                               << static_cast<QMouseEvent*>(event)->position();
            }
        }
        return false;
    }

private:
    int m_moves = 0;
};
} // namespace

// The colour schemes made from the egui themes (resources/color-schemes) sit in
// <prefix>/share/lumaprint-kde/color-schemes, in the build tree next to the binary. KDE finds
// colour schemes in the "color-schemes" folder of each data directory: adding ours to this
// process's XDG_DATA_DIRS offers them here without listing them in other KDE programs.
void addOwnColorSchemes() {
    const QFileInfo exe(QStringLiteral("/proc/self/exe"));
    const QDir dir = QFileInfo(exe.canonicalFilePath()).dir();
    for (const QString& candidate : {dir.filePath(QStringLiteral("../share/lumaprint-kde")),
                                     dir.filePath(QStringLiteral("share/lumaprint-kde"))}) {
        if (QDir(candidate + QStringLiteral("/color-schemes")).exists()) {
            QByteArray dirs = qgetenv("XDG_DATA_DIRS");
            if (dirs.isEmpty()) {
                dirs = QByteArrayLiteral("/usr/local/share:/usr/share"); // the XDG default
            }
            qputenv("XDG_DATA_DIRS", QDir::cleanPath(candidate).toLocal8Bit() + ':' + dirs);
            return;
        }
    }
}

int main(int argc, char** argv) {
    addOwnColorSchemes();
    // The canvas is a QOpenGLWindow of its own; sharing contexts keeps it working when the
    // window container is re-created (another monitor colour space).
    QCoreApplication::setAttribute(Qt::AA_ShareOpenGLContexts);
    // The canvas is a native window. Without this, Qt makes all its sibling widgets native as
    // well, the docks included: on Wayland a dock then loses its
    // surface when it is pulled out, and Qt cannot start the drag that moves it
    // ("origin window could not be found").
    QCoreApplication::setAttribute(Qt::AA_DontCreateNativeWidgetSiblings);
    QApplication app(argc, argv);
    if (lcDnd().isDebugEnabled()) {
        app.installEventFilter(new DndLogger(&app));
    }

    // LumaPrint's own texts are translated by lumaprint-i18n (T()); the domain only serves the
    // few KDE Frameworks strings (about dialog, standard actions use their own catalogs).
    KLocalizedString::setApplicationDomain(QByteArrayLiteral("lumaprint-kde"));
    char* rawVersion = lp_version();
    const QString version = rawVersion ? QString::fromUtf8(rawVersion) : QStringLiteral(LUMAPRINT_VERSION);
    lp_string_free(rawVersion);
    KAboutData about(QStringLiteral("lumaprint-kde"), QStringLiteral("LumaPrint"), version,
                     lumaprint::T("Fine-art print layout and color management studio"),
                     KAboutLicense::GPL_V3, QStringLiteral("© 2026 René Fritz"), QString(),
                     QStringLiteral("https://github.com/colorcube/lumaprint"));
    about.setLicense(KAboutLicense::GPL_V3, KAboutLicense::OrLaterVersions);
    about.addAuthor(QStringLiteral("René Fritz"));
    about.setDesktopFileName(QStringLiteral("de.colorcube.lumaprint-kde"));
    KAboutData::setApplicationData(about);
    QApplication::setWindowIcon(QIcon::fromTheme(QStringLiteral("de.colorcube.lumaprint"),
                                                 QIcon(QStringLiteral(":/icons/lumaprint.svg"))));

    QCommandLineParser parser;
    about.setupCommandLine(&parser);
    parser.addPositionalArgument(QStringLiteral("paths"), lumaprint::T("Images or folders to add to the image pool"),
                                 QStringLiteral("[paths…]"));
    parser.process(app);
    about.processCommandLine(&parser);

    QStringList paths;
    for (const QString& p : parser.positionalArguments()) {
        paths.append(QDir::current().absoluteFilePath(p));
    }

    auto* window = new lumaprint::MainWindow(paths);
    window->setAttribute(Qt::WA_DeleteOnClose);
    window->show();

    // Developer aids for checks without a person at the screen: LUMAPRINT_KDE_DEMO=1 loads
    // the demo images (2: also distributes them onto the sheets; 3: the scene of the overview
    // screenshot with assets/screenshot-images, run from the repository root),
    // LUMAPRINT_KDE_SNAPSHOT=<dir> saves window.png/canvas.png and quits.
    if (const int demo = qEnvironmentVariableIntValue("LUMAPRINT_KDE_DEMO"); demo >= 3) {
        window->overviewDemo();
    } else if (demo > 0) {
        window->importDemo(demo >= 2);
    }
    const QString snapshotDir = qEnvironmentVariable("LUMAPRINT_KDE_SNAPSHOT");
    if (!snapshotDir.isEmpty()) {
        QTimer::singleShot(4000, window, [window, snapshotDir] {
            window->saveSnapshot(snapshotDir);
            QTimer::singleShot(1500, qApp, &QApplication::quit); // the canvas saves its next frame
        });
    }
    return app.exec();
}
