#include "PoolDock.h"

#include "Widgets.h"

#include <QCheckBox>
#include <QDrag>
#include <QLoggingCategory>
#include <QDragEnterEvent>
#include <QHBoxLayout>
#include <QMenu>
#include <QMimeData>
#include <QPainter>
#include <QPushButton>
#include <QVBoxLayout>

Q_DECLARE_LOGGING_CATEGORY(lcDnd)

namespace lumaprint {

namespace {
constexpr int kThumb = 96;
const int kIdRole = Qt::UserRole + 1;

QIcon squareIcon(const QImage& img) {
    QPixmap pm(kThumb, kThumb);
    pm.fill(Qt::transparent);
    if (!img.isNull()) {
        QPainter p(&pm);
        const QImage scaled = img.scaled(kThumb, kThumb, Qt::KeepAspectRatio, Qt::SmoothTransformation);
        p.drawImage((kThumb - scaled.width()) / 2, (kThumb - scaled.height()) / 2, scaled);
    }
    return QIcon(pm);
}
} // namespace

PoolList::PoolList(Bridge* bridge, QWidget* parent) : QListWidget(parent), m_bridge(bridge) {
    enableDragAndDrop();
    setSelectionMode(QAbstractItemView::SingleSelection);
}

void PoolList::enableDragAndDrop() {
    // QListView::setViewMode() and setMovement() switch dragging and dropping off again, so this
    // runs after every change of the view mode.
    setDragEnabled(true);
    setAcceptDrops(true);
    viewport()->setAcceptDrops(true);
    setDropIndicatorShown(false);
    setDragDropMode(QAbstractItemView::DragDrop);
    setDefaultDropAction(Qt::CopyAction);
}

QStringList PoolList::mimeTypes() const {
    return {QString::fromLatin1(kPayloadMime), QStringLiteral("text/uri-list")};
}

QMimeData* PoolList::mimeData(const QList<QListWidgetItem*>& items) const {
    if (items.isEmpty()) {
        return nullptr;
    }
    const auto id = items.first()->data(kIdRole).toULongLong();
    return payloadMimeData(QJsonObject{{QStringLiteral("PoolImage"), static_cast<qint64>(id)}});
}

void PoolList::startDrag(Qt::DropActions supportedActions) {
    Q_UNUSED(supportedActions);
    QListWidgetItem* item = currentItem();
    if (!item) {
        return;
    }
    auto* drag = new QDrag(this);
    drag->setMimeData(mimeData({item}));
    drag->setPixmap(item->icon().pixmap(64, 64));
    qCDebug(lcDnd) << "pool drag starts" << item->data(kIdRole);
    const Qt::DropAction result = drag->exec(Qt::CopyAction | Qt::MoveAction, Qt::CopyAction);
    qCDebug(lcDnd) << "pool drag ended" << result;
}

void PoolList::dragEnterEvent(QDragEnterEvent* event) {
    const QJsonObject payload = payloadFromMime(event->mimeData());
    if (payload.contains(QStringLiteral("PageSlot")) || !localPathsFromMime(event->mimeData()).isEmpty()) {
        event->acceptProposedAction();
        return;
    }
    event->ignore();
}

void PoolList::dragMoveEvent(QDragMoveEvent* event) {
    const QJsonObject payload = payloadFromMime(event->mimeData());
    if (payload.contains(QStringLiteral("PageSlot")) || !localPathsFromMime(event->mimeData()).isEmpty()) {
        event->acceptProposedAction();
        return;
    }
    event->ignore();
}

void PoolList::dropEvent(QDropEvent* event) {
    const QJsonObject payload = payloadFromMime(event->mimeData());
    if (payload.contains(QStringLiteral("PageSlot"))) {
        // A placed image dragged back into the pool leaves its frame.
        m_bridge->action("Drop", QJsonObject{{QStringLiteral("payload"), payload},
                                             {QStringLiteral("target"), QStringLiteral("Pool")},
                                             {QStringLiteral("alt"), false}});
        event->acceptProposedAction();
        return;
    }
    const QStringList paths = localPathsFromMime(event->mimeData());
    if (!paths.isEmpty()) {
        emit importRequested(paths);
        event->acceptProposedAction();
    }
}

PoolDock::PoolDock(Bridge* bridge, QWidget* parent)
    : QWidget(parent), m_bridge(bridge), m_list(new PoolList(bridge, this)),
      m_unplacedOnly(new QCheckBox(T("Show unplaced only"), this)),
      m_distribute(new QPushButton(QIcon::fromTheme(QStringLiteral("distribute-randomize")),
                                   T("Distribute onto sheets"), this)) {
    auto* add = new QPushButton(QIcon::fromTheme(QStringLiteral("list-add")), T("Add…"), this);
    add->setToolTip(T("Choose images or folders to add to the image pool (or drag and drop them here)"));
    m_distribute->setToolTip(
        T("Automatically distributes pool images onto free slots and adds new sheets when needed"));
    auto* buttons = new QHBoxLayout();
    buttons->addWidget(add);
    buttons->addWidget(m_distribute);
    buttons->addStretch(1);

    m_list->setIconSize(QSize(kThumb, kThumb));
    m_list->setToolTip(T("Drag onto the sheet or a slot (double-click to place, right-click for actions)"));
    m_list->setContextMenuPolicy(Qt::CustomContextMenu);
    m_list->setWordWrap(true);
    m_list->setUniformItemSizes(true);

    auto* layout = new QVBoxLayout(this);
    layout->setContentsMargins(4, 4, 4, 4);
    layout->addLayout(buttons);
    layout->addWidget(m_unplacedOnly);
    layout->addWidget(m_list, 1);

    connect(add, &QPushButton::clicked, this, &PoolDock::addRequested);
    connect(m_distribute, &QPushButton::clicked, this, [this] {
        m_bridge->exec("AutoDistributePoolImages", QJsonObject{{QStringLiteral("only_unassigned"), true}});
    });
    connect(m_unplacedOnly, &QCheckBox::toggled, this, [this](bool on) {
        m_bridge->action("SetViewState", QJsonObject{{QStringLiteral("PoolFilterUnassignedOnly"), on}});
    });
    connect(m_list, &QListWidget::itemClicked, this, [this](QListWidgetItem* item) {
        m_bridge->action("SelectPoolImage",
                         QJsonObject{{QStringLiteral("image_id"), item->data(kIdRole).toLongLong()}});
    });
    connect(m_list, &QListWidget::itemDoubleClicked, this, [this](QListWidgetItem* item) {
        const QJsonObject st = m_bridge->queryObject("state");
        m_bridge->exec("PlacePoolImageOnSheet",
                       QJsonObject{{QStringLiteral("image_id"), item->data(kIdRole).toLongLong()},
                                   {QStringLiteral("page_index"), st.value(QStringLiteral("active_page"))},
                                   {QStringLiteral("slot_index"), QJsonValue()}});
    });
    connect(m_list, &QWidget::customContextMenuRequested, this, &PoolDock::showContextMenu);
    connect(m_list, &PoolList::importRequested, this, &PoolDock::importRequested);
    connect(m_bridge, &Bridge::changed, this, &PoolDock::refresh);
    refresh();
}

void PoolDock::setHorizontal(bool horizontal) {
    m_list->setViewMode(horizontal ? QListView::IconMode : QListView::ListMode);
    m_list->setFlow(horizontal ? QListView::LeftToRight : QListView::TopToBottom);
    m_list->setWrapping(horizontal);
    m_list->setResizeMode(QListView::Adjust);
    m_list->setMovement(QListView::Static);
    m_list->setGridSize(horizontal ? QSize(kThumb + 48, kThumb + 64) : QSize());
    m_list->enableDragAndDrop();
    refresh();
}

quint64 PoolDock::idAt(int row) const {
    const QListWidgetItem* item = m_list->item(row);
    return item ? item->data(kIdRole).toULongLong() : 0;
}

void PoolDock::refresh() {
    const QJsonArray pool = m_bridge->queryArray("pool");
    const QJsonObject st = m_bridge->queryObject("state");
    const bool unplacedOnly = st.value(QStringLiteral("pool_filter_unassigned_only")).toBool();
    {
        const QSignalBlocker block(m_unplacedOnly);
        m_unplacedOnly->setChecked(unplacedOnly);
    }
    m_distribute->setEnabled(!pool.isEmpty());

    struct Entry {
        quint64 id;
        QIcon icon;
        QString text;
        QString tip;
        bool placed;
        bool selected;
    };
    QVector<Entry> entries;
    QHash<quint64, QIcon> thumbs;
    for (const QJsonValue& v : pool) {
        const QJsonObject img = v.toObject();
        const auto id = static_cast<quint64>(img.value(QStringLiteral("id")).toDouble());
        const bool placed = img.value(QStringLiteral("placed")).toBool();
        QIcon icon = m_thumbs.value(id);
        if (icon.isNull()) {
            icon = squareIcon(m_bridge->imageThumbnail(id, kThumb * 2, kThumb * 2));
        }
        thumbs.insert(id, icon);
        if (unplacedOnly && placed) {
            continue;
        }
        entries.append(Entry{id, icon,
                             img.value(QStringLiteral("name")).toString() + QLatin1Char('\n') +
                                 img.value(QStringLiteral("detail")).toString() + QLatin1Char('\n') +
                                 img.value(QStringLiteral("usage")).toString(),
                             img.value(QStringLiteral("path")).toString(), placed,
                             img.value(QStringLiteral("selected")).toBool() &&
                                 st.value(QStringLiteral("pool_selected")).toBool()});
    }
    m_thumbs = thumbs;

    // Items are updated in place while the images stay the same: rebuilding the list on every
    // change would cancel a running double-click or drag (the pressed item would vanish).
    bool sameIds = m_list->count() == entries.size();
    for (int row = 0; sameIds && row < entries.size(); ++row) {
        sameIds = m_list->item(row)->data(kIdRole).toULongLong() == entries.at(row).id;
    }
    const QSignalBlocker block(m_list);
    if (!sameIds) {
        m_list->clear();
        for (const Entry& e : std::as_const(entries)) {
            auto* item = new QListWidgetItem(m_list);
            item->setData(kIdRole, static_cast<qulonglong>(e.id));
        }
    }
    QListWidgetItem* current = nullptr;
    for (int row = 0; row < entries.size(); ++row) {
        const Entry& e = entries.at(row);
        QListWidgetItem* item = m_list->item(row);
        if (item->text() != e.text) {
            item->setText(e.text);
        }
        item->setIcon(e.icon);
        item->setToolTip(e.tip);
        QFont f = m_list->font();
        f.setItalic(!e.placed);
        if (item->font() != f) {
            item->setFont(f);
        }
        if (e.selected) {
            current = item;
        }
    }
    if (current) {
        if (m_list->currentItem() != current) {
            m_list->setCurrentItem(current);
        }
        current->setSelected(true);
    } else {
        m_list->clearSelection();
    }
}

void PoolDock::showContextMenu(const QPoint& pos) {
    QListWidgetItem* item = m_list->itemAt(pos);
    if (!item) {
        QMenu menu(this);
        menu.addAction(QIcon::fromTheme(QStringLiteral("list-add")), T("Add…"), this, &PoolDock::addRequested);
        menu.exec(m_list->viewport()->mapToGlobal(pos));
        return;
    }
    const qint64 id = item->data(kIdRole).toLongLong();
    const QJsonObject st = m_bridge->queryObject("state");
    const int page = st.value(QStringLiteral("active_page")).toInt();
    const int slot = st.value(QStringLiteral("active_slot")).toInt();
    m_bridge->action("SelectPoolImage", QJsonObject{{QStringLiteral("image_id"), id}});

    QMenu menu(this);
    menu.addAction(QIcon::fromTheme(QStringLiteral("insert-image")), T("Place on the active sheet"), this, [this, id, page] {
        m_bridge->exec("PlacePoolImageOnSheet", QJsonObject{{QStringLiteral("image_id"), id},
                                                             {QStringLiteral("page_index"), page},
                                                             {QStringLiteral("slot_index"), QJsonValue()}});
    });
    menu.addAction(QIcon::fromTheme(QStringLiteral("go-jump")),
                   Tf("Put on sheet {page} · slot {slot}",
                      {{"page", QString::number(page + 1)}, {"slot", QString::number(slot + 1)}}),
                   this, [this, id, page, slot] {
                       m_bridge->exec("AssignImageToPageSlot",
                                      QJsonObject{{QStringLiteral("page_index"), page},
                                                  {QStringLiteral("slot_index"), slot},
                                                  {QStringLiteral("image_id"), id}});
                   });
    menu.addAction(QIcon::fromTheme(QStringLiteral("document-new")), T("Put on a new sheet"), this, [this, id] {
        m_bridge->exec("AddPage", QJsonObject{{QStringLiteral("initial_image_id"), id}});
    });
    menu.addSeparator();
    menu.addAction(QIcon::fromTheme(QStringLiteral("transform-crop")), T("Crop image…"), this,
                   [this, id] { emit cropRequested(static_cast<quint64>(id)); });
    menu.addAction(QIcon::fromTheme(QStringLiteral("object-rotate-right")), T("Rotate 90° right"), this, [this, id] {
        m_bridge->action("RotateImage", QJsonObject{{QStringLiteral("image_id"), id}, {QStringLiteral("delta_deg"), 90}});
    });
    menu.addAction(QIcon::fromTheme(QStringLiteral("object-rotate-left")), T("Rotate 90° left"), this, [this, id] {
        m_bridge->action("RotateImage", QJsonObject{{QStringLiteral("image_id"), id}, {QStringLiteral("delta_deg"), -90}});
    });
    menu.addAction(QIcon::fromTheme(QStringLiteral("object-flip-horizontal")), T("Flip horizontally"), this, [this, id] {
        m_bridge->action("FlipImage", QJsonObject{{QStringLiteral("image_id"), id}, {QStringLiteral("horizontal"), true}});
    });
    menu.addAction(QIcon::fromTheme(QStringLiteral("object-flip-vertical")), T("Flip vertically"), this, [this, id] {
        m_bridge->action("FlipImage", QJsonObject{{QStringLiteral("image_id"), id}, {QStringLiteral("horizontal"), false}});
    });
    menu.addSeparator();
    menu.addAction(QIcon::fromTheme(QStringLiteral("edit-delete")), T("Remove from image pool"), this, [this, id] {
        m_bridge->exec("RemoveImage", QJsonObject{{QStringLiteral("image_id"), id}});
    });
    menu.exec(m_list->viewport()->mapToGlobal(pos));
}

} // namespace lumaprint
