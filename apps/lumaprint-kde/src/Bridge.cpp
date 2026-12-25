#include "Bridge.h"

#include <QElapsedTimer>
#include <QLocale>
#include <QThread>
#include <QTimer>

namespace lumaprint {

namespace {

QString takeString(char* raw) {
    if (!raw) {
        return {};
    }
    QString s = QString::fromUtf8(raw);
    lp_string_free(raw);
    return s;
}

QByteArray toJson(const QJsonValue& value) {
    if (value.isObject()) {
        return QJsonDocument(value.toObject()).toJson(QJsonDocument::Compact);
    }
    if (value.isArray()) {
        return QJsonDocument(value.toArray()).toJson(QJsonDocument::Compact);
    }
    // Scalars: wrap in an array and strip the brackets.
    QByteArray arr = QJsonDocument(QJsonArray{value}).toJson(QJsonDocument::Compact);
    return arr.mid(1, arr.size() - 2);
}

QJsonValue parseJson(const QString& text) {
    if (text.isEmpty()) {
        return {};
    }
    const QByteArray wrapped = QByteArray("[") + text.toUtf8() + QByteArray("]");
    const QJsonDocument doc = QJsonDocument::fromJson(wrapped);
    if (!doc.isArray() || doc.array().isEmpty()) {
        return {};
    }
    return doc.array().first();
}

/// Wraps the pixels of `img` in a QImage without copying them; the QImage frees them through
/// lp_image_free when its last copy goes away. `img` is empty afterwards.
QImage takeImage(LpImage& img) {
    const qsizetype w = img.width;
    const qsizetype h = img.height;
    const qsizetype bpp = img.bytes_per_channel == 2 ? 8 : 4;
    const bool valid = img.data && w > 0 && h > 0 && w <= 32767 && h <= 32767 &&
                       (img.bytes_per_channel == 1 || img.bytes_per_channel == 2) &&
                       img.len >= static_cast<size_t>(w * h * bpp);
    if (!valid) {
        lp_image_free(&img);
        return {};
    }
    auto* owned = new LpImage(img);
    img = LpImage{};
    return QImage(
        owned->data, static_cast<int>(w), static_cast<int>(h), w * bpp,
        bpp == 8 ? QImage::Format_RGBA64 : QImage::Format_RGBA8888,
        [](void* info) {
            auto* image = static_cast<LpImage*>(info);
            lp_image_free(image);
            delete image;
        },
        owned);
}

} // namespace

QString T(const char* english) {
    if (!english) {
        return {};
    }
    char* raw = lp_tr(english);
    if (!raw) {
        return QString::fromUtf8(english);
    }
    return takeString(raw);
}

QString Tf(const char* english, std::initializer_list<std::pair<const char*, QString>> args) {
    QString text = T(english);
    for (const auto& [name, value] : args) {
        text.replace(QLatin1Char('{') + QString::fromUtf8(name) + QLatin1Char('}'), value);
    }
    return text;
}

QString fmtNum(double value, int decimals) {
    return QLocale().toString(value, 'f', decimals);
}

Bridge::Bridge(bool persistSettings, QObject* parent)
    : QObject(parent), m_handle(lp_create(persistSettings)), m_jobTimer(new QTimer(this)) {
    m_lastGeneration = generation();
    // Jobs run on threads in the Rust core; they are polled here, so no callback ever comes
    // from another thread.
    m_jobTimer->setInterval(100);
    connect(m_jobTimer, &QTimer::timeout, this, &Bridge::pollJobs);
}

QJsonObject Bridge::startJob(const char* name, const QJsonValue& args) {
    const QJsonObject answer = query(name, args).toObject();
    if (answer.value(QStringLiteral("ok")).toBool()) {
        m_jobs.append(static_cast<quint64>(answer.value(QStringLiteral("id")).toDouble()));
        if (!m_jobTimer->isActive()) {
            m_jobTimer->start();
        }
        // First progress (and an import's first image) right away, but only after the caller
        // stored the id: a job that ends at once must not report before.
        QTimer::singleShot(0, this, &Bridge::pollJobs);
    }
    notifyIfChanged();
    return answer;
}

void Bridge::cancelJob(quint64 id) {
    query("job.cancel", QJsonObject{{QStringLiteral("id"), static_cast<qint64>(id)}});
    pollJobs();
}

void Bridge::pollJobs() {
    const QList<quint64> ids = m_jobs;
    for (quint64 id : ids) {
        const QJsonValue v = query("job.poll", QJsonObject{{QStringLiteral("id"), static_cast<qint64>(id)}});
        if (!v.isObject()) {
            m_jobs.removeAll(id); // unknown to the core (should not happen)
            continue;
        }
        const QJsonObject status = v.toObject();
        if (status.value(QStringLiteral("running")).toBool()) {
            emit jobProgress(status);
        } else {
            m_jobs.removeAll(id);
            emit jobFinished(status);
        }
    }
    if (m_jobs.isEmpty()) {
        m_jobTimer->stop();
    }
    notifyIfChanged(); // imported images, notices
}

void Bridge::cancelJobsAndWait(int ms) {
    for (quint64 id : std::as_const(m_jobs)) {
        query("job.cancel", QJsonObject{{QStringLiteral("id"), static_cast<qint64>(id)}});
    }
    QElapsedTimer clock;
    clock.start();
    while (!m_jobs.isEmpty() && clock.elapsed() < ms) {
        pollJobs();
        if (!m_jobs.isEmpty()) {
            QThread::msleep(20);
        }
    }
}

Bridge::~Bridge() {
    if (m_handle) {
        lp_string_free(lp_query(m_handle, "save_settings", nullptr));
        lp_destroy(m_handle);
        m_handle = nullptr;
    }
}

bool Bridge::exec(const QJsonValue& command) {
    const QByteArray json = toJson(command);
    const bool ok = lp_exec(m_handle, json.constData());
    notifyIfChanged();
    return ok;
}

bool Bridge::exec(const char* name, const QJsonValue& payload) {
    return exec(QJsonObject{{QString::fromUtf8(name), payload}});
}

bool Bridge::action(const QJsonValue& action) {
    const QByteArray json = toJson(action);
    const bool ok = lp_action(m_handle, json.constData());
    notifyIfChanged();
    return ok;
}

bool Bridge::action(const char* name, const QJsonValue& payload) {
    return action(QJsonObject{{QString::fromUtf8(name), payload}});
}

QJsonValue Bridge::query(const char* name, const QJsonValue& args) {
    const QByteArray json = args.isUndefined() || args.isNull() ? QByteArray("null") : toJson(args);
    const QJsonValue result = parseJson(takeString(lp_query(m_handle, name, json.constData())));
    return result;
}

QJsonObject Bridge::canvasEvent(const QJsonObject& event) {
    const QByteArray json = QJsonDocument(event).toJson(QJsonDocument::Compact);
    const QJsonValue result = parseJson(takeString(lp_canvas_event(m_handle, json.constData())));
    const QString type = event.value(QStringLiteral("type")).toString();
    if (type != QStringLiteral("hover") && type != QStringLiteral("handles")) {
        notifyIfChanged();
    }
    return result.toObject();
}

QImage Bridge::renderSheet(int page, int dpi) {
    LpImage img{};
    lp_render_sheet(m_handle, static_cast<uint32_t>(std::max(0, page)),
                    static_cast<uint32_t>(std::max(1, dpi)), &img);
    return takeImage(img);
}

QImage Bridge::sheetThumbnail(int page, int longPx) {
    LpImage img{};
    lp_sheet_thumbnail(m_handle, static_cast<uint32_t>(std::max(0, page)),
                       static_cast<uint32_t>(std::max(16, longPx)), &img);
    return takeImage(img);
}

QImage Bridge::imageThumbnail(quint64 imageId, int maxW, int maxH) {
    LpImage img{};
    lp_image_thumbnail(m_handle, imageId, static_cast<uint32_t>(std::max(1, maxW)),
                       static_cast<uint32_t>(std::max(1, maxH)), &img);
    return takeImage(img);
}

quint64 Bridge::generation() const {
    return lp_generation(m_handle);
}

void Bridge::flushNotices() {
    const QJsonArray list = query("notices").toArray();
    for (const QJsonValue& v : list) {
        const QJsonObject n = v.toObject();
        emit notice(n.value(QStringLiteral("error")).toBool(), n.value(QStringLiteral("text")).toString());
    }
}

void Bridge::notifyIfChanged() {
    flushNotices();
    const quint64 gen = generation();
    if (gen != m_lastGeneration) {
        m_lastGeneration = gen;
        emit changed();
    }
}

void Bridge::forceChanged() {
    m_lastGeneration = generation();
    emit changed();
}

} // namespace lumaprint
