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
#include <QIcon>
#include <QSurfaceFormat>
#include <QTimer>

int main(int argc, char** argv) {
    // The canvas is a QOpenGLWindow of its own; sharing contexts keeps it working when the
    // window container is re-created (another monitor colour space).
    QCoreApplication::setAttribute(Qt::AA_ShareOpenGLContexts);
    QApplication app(argc, argv);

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
    // the demo images (2: also distributes them onto the sheets), LUMAPRINT_KDE_SNAPSHOT=<dir> saves window.png/canvas.png and quits.
    if (const int demo = qEnvironmentVariableIntValue("LUMAPRINT_KDE_DEMO"); demo > 0) {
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
