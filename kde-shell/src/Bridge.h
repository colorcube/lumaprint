// C++ side of the lumaprint-ffi bridge: one Bridge owns the Rust shell model and is shared by
// all windows, docks and dialogs of lumaprint-kde.
//
// Every document change goes through exec() (engine command) or action() (shell action);
// both emit changed() once the model's generation moved, so all views refresh from the
// view-model queries. Texts come translated from Rust via T().
#pragma once

#include "lumaprint_ffi.h"

#include <QImage>

#include <algorithm>
#include <initializer_list>
#include <utility>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QJsonValue>
#include <QObject>
#include <QString>

namespace lumaprint {

/// Translates an English LumaPrint UI text into the system language (lumaprint-i18n).
QString T(const char* english);
/// T() with `{name}` placeholders filled from `args` (name, value pairs).
QString Tf(const char* english, std::initializer_list<std::pair<const char*, QString>> args);

/// Locale-aware number formatting for labels (spin boxes use QLocale themselves).
QString fmtNum(double value, int decimals);

class Bridge : public QObject {
    Q_OBJECT
public:
    explicit Bridge(bool persistSettings, QObject* parent = nullptr);
    ~Bridge() override;

    Bridge(const Bridge&) = delete;
    Bridge& operator=(const Bridge&) = delete;

    LpShell* handle() const { return m_handle; }

    /// Engine command as JSON value, e.g. QJsonValue("Undo") or {"SetCopies": 3}.
    bool exec(const QJsonValue& command);
    /// Convenience for a command with payload: exec({name: payload}).
    bool exec(const char* name, const QJsonValue& payload);
    /// Shell action (lumaprint_shell::controller::ShellAction) as JSON value.
    bool action(const QJsonValue& action);
    bool action(const char* name, const QJsonValue& payload);

    /// Named view-model query (see crates/shell/src/vm.rs and crates/ffi/src/lib.rs).
    QJsonValue query(const char* name, const QJsonValue& args = QJsonValue());
    QJsonObject queryObject(const char* name, const QJsonValue& args = QJsonValue()) {
        return query(name, args).toObject();
    }
    QJsonArray queryArray(const char* name, const QJsonValue& args = QJsonValue()) {
        return query(name, args).toArray();
    }

    /// Named query that changes the model (panel operations such as "printer.select",
    /// "layout.patch", "color.softproof", "print"): like query(), then notifyIfChanged().
    QJsonValue op(const char* name, const QJsonValue& args = QJsonValue()) {
        QJsonValue result = query(name, args);
        notifyIfChanged();
        return result;
    }

    /// Canvas pointer event (see lp_canvas_event).
    QJsonObject canvasEvent(const QJsonObject& event);

    /// 16-bit RGBA sheet preview in the display colour space (for the canvas surface).
    QImage renderSheet(int page, int dpi);
    /// 8-bit sRGB sheet thumbnail.
    QImage sheetThumbnail(int page, int longPx);
    /// 8-bit sRGB thumbnail of a pool image.
    QImage imageThumbnail(quint64 imageId, int maxW, int maxH);

    quint64 generation() const;

    /// Emits changed() if the model changed since the last call (also after notices).
    void notifyIfChanged();
    /// Forces changed() (e.g. after the display colour space switched).
    void forceChanged();

signals:
    /// The document or UI state changed; views re-query what they show.
    void changed();
    /// A message for the notification area.
    void notice(bool error, const QString& text);

private:
    void flushNotices();

    LpShell* m_handle = nullptr;
    quint64 m_lastGeneration = 0;
};

} // namespace lumaprint
