#include "SheetsDock.h"

#include "Widgets.h"

#include <QDrag>
#include <QDragEnterEvent>
#include <QMenu>
#include <QMimeData>
#include <QPainter>
#include <QStyle>

namespace lumaprint {

namespace {
const int kPageRole = Qt::UserRole + 1;
constexpr int kAddCard = -1;
constexpr int kThumb = 120;

QIcon cardIcon(const QImage& img) {
    QPixmap pm(kThumb, kThumb);
    pm.fill(Qt::transparent);
    QPainter p(&pm);
    if (!img.isNull()) {
        const QImage scaled = img.scaled(kThumb - 8, kThumb - 8, Qt::KeepAspectRatio, Qt::SmoothTransformation);
        const QPoint at((kThumb - scaled.width()) / 2, (kThumb - scaled.height()) / 2);
        p.fillRect(QRect(at + QPoint(2, 3), scaled.size()), QColor(0, 0, 0, 60));
        p.drawImage(at, scaled);
    }
    return QIcon(pm);
}

/// The "new sheet" card: a dashed blank sheet with a small plus (same size as a sheet card).
QIcon addCardIcon(const QPalette& pal) {
    const qreal dpr = 2.0;
    QPixmap pm(QSize(kThumb, kThumb) * dpr);
    pm.setDevicePixelRatio(dpr);
    pm.fill(Qt::transparent);
    QPainter p(&pm);
    p.setRenderHint(QPainter::Antialiasing);
    const QRectF sheet(kThumb * 0.5 - 30, kThumb * 0.5 - 40, 60, 80);
    QPen pen(pal.color(QPalette::Mid), 1.5, Qt::DashLine);
    p.setPen(pen);
    p.setBrush(Qt::NoBrush);
    p.drawRoundedRect(sheet, 3, 3);
    const QIcon plus = QIcon::fromTheme(QStringLiteral("list-add"));
    plus.paint(&p, QRectF(sheet.center() - QPointF(11, 11), QSizeF(22, 22)).toRect());
    return QIcon(pm);
}
} // namespace

SheetsDock::SheetsDock(Bridge* bridge, QWidget* parent) : QListWidget(parent), m_bridge(bridge) {
    setViewMode(QListView::IconMode);
    setIconSize(QSize(kThumb, kThumb));
    setMovement(QListView::Static);
    setResizeMode(QListView::Adjust);
    setUniformItemSizes(true);
    setWordWrap(true);
    setHorizontal(false);
    setDragEnabled(true);
    setAcceptDrops(true);
    setDropIndicatorShown(false);
    setDragDropMode(QAbstractItemView::DragDrop);
    setSelectionMode(QAbstractItemView::SingleSelection);
    setContextMenuPolicy(Qt::CustomContextMenu);
    setToolTip(T("Click to edit a sheet, drag to reorder, drop pool images onto a sheet"));

    m_thumbTimer.setSingleShot(true);
    m_thumbTimer.setInterval(120);
    connect(&m_thumbTimer, &QTimer::timeout, this, &SheetsDock::rebuildThumbnails);

    connect(this, &QListWidget::itemClicked, this, [this](QListWidgetItem* item) {
        const int page = item->data(kPageRole).toInt();
        if (page == kAddCard) {
            m_bridge->exec("AddPage", QJsonObject{{QStringLiteral("initial_image_id"), QJsonValue()}});
        } else {
            m_bridge->exec("SelectPage", QJsonObject{{QStringLiteral("page_index"), page}});
            m_bridge->action(QJsonValue(QStringLiteral("ClearSelection")));
        }
    });
    connect(this, &QListWidget::itemDoubleClicked, this, [this](QListWidgetItem* item) {
        if (item->data(kPageRole).toInt() != kAddCard) {
            m_bridge->exec("SetCanvasViewMode", QStringLiteral("SinglePage"));
        }
    });
    connect(this, &QWidget::customContextMenuRequested, this, [this](const QPoint& pos) {
        bool add = false;
        const int page = pageAt(pos, &add);
        if (page < 0) {
            return;
        }
        QMenu menu(this);
        fillPageMenu(&menu, m_bridge, page);
        menu.exec(viewport()->mapToGlobal(pos));
    });
    connect(m_bridge, &Bridge::changed, this, &SheetsDock::refresh);
    refresh();
}

void SheetsDock::setHorizontal(bool horizontal) {
    m_horizontal = horizontal;
    // Docked left or right the cards wrap into as many columns as fit; at the top or bottom they
    // form one row that scrolls sideways.
    setFlow(QListView::LeftToRight);
    setWrapping(!horizontal);
    setHorizontalScrollBarPolicy(horizontal ? Qt::ScrollBarAsNeeded : Qt::ScrollBarAlwaysOff);
    const int text = fontMetrics().lineSpacing() * 2;
    setGridSize(QSize(kThumb + 24, kThumb + text + 12));
    // QListView::setFlow()/setMovement() may switch dragging and dropping off.
    setDragEnabled(true);
    setAcceptDrops(true);
    viewport()->setAcceptDrops(true);
    setDragDropMode(QAbstractItemView::DragDrop);
    setMinimumHeight(horizontal ? gridSize().height() + 2 * frameWidth() +
                                      style()->pixelMetric(QStyle::PM_ScrollBarExtent) + 4
                                : 0);
}

void SheetsDock::fillPageMenu(QMenu* menu, Bridge* bridge, int page) {
    const int count = bridge->queryObject("state").value(QStringLiteral("page_count")).toInt();
    menu->addSection(Tf("Sheet {page}", {{"page", QString::number(page + 1)}}));
    QAction* left = menu->addAction(QIcon::fromTheme(QStringLiteral("go-previous")), T("Move left"));
    left->setEnabled(page > 0);
    QObject::connect(left, &QAction::triggered, bridge, [bridge, page] {
        bridge->exec("MovePage", QJsonObject{{QStringLiteral("from_index"), page}, {QStringLiteral("to_index"), page - 1}});
    });
    QAction* right = menu->addAction(QIcon::fromTheme(QStringLiteral("go-next")), T("Move right"));
    right->setEnabled(page + 1 < count);
    QObject::connect(right, &QAction::triggered, bridge, [bridge, page] {
        bridge->exec("MovePage", QJsonObject{{QStringLiteral("from_index"), page}, {QStringLiteral("to_index"), page + 1}});
    });
    menu->addSeparator();
    QObject::connect(menu->addAction(QIcon::fromTheme(QStringLiteral("edit-copy")), T("Duplicate sheet")),
                     &QAction::triggered, bridge, [bridge, page] {
                         bridge->exec("DuplicatePage", QJsonObject{{QStringLiteral("page_index"), page}});
                     });
    QObject::connect(menu->addAction(QIcon::fromTheme(QStringLiteral("edit-clear")), T("Clear all slots")),
                     &QAction::triggered, bridge, [bridge, page] {
                         bridge->exec("ClearPageSlots", QJsonObject{{QStringLiteral("page_index"), page}});
                     });
    QAction* remove =
        menu->addAction(QIcon::fromTheme(QStringLiteral("edit-delete")), T("Remove sheet (images stay in the pool)"));
    remove->setEnabled(count > 1);
    QObject::connect(remove, &QAction::triggered, bridge, [bridge, page] {
        bridge->exec("RemovePage", QJsonObject{{QStringLiteral("page_index"), page}});
    });
}

int SheetsDock::pageAt(const QPoint& pos, bool* onAddCard) const {
    const QListWidgetItem* item = itemAt(pos);
    if (!item) {
        return -1;
    }
    const int page = item->data(kPageRole).toInt();
    if (onAddCard) {
        *onAddCard = page == kAddCard;
    }
    return page;
}

void SheetsDock::refresh() {
    const QJsonArray pages = m_bridge->queryArray("pages");
    const QString key = m_bridge->query("render_key").toString();
    if (key != m_renderKey || m_thumbs.size() != pages.size()) {
        m_renderKey = key;
        m_thumbTimer.start();
    }
    // Cards are updated in place while the number of sheets stays the same, so a running click,
    // double-click or drag keeps its item.
    const QSignalBlocker block(this);
    if (count() != pages.size() + 1) {
        clear();
        for (int i = 0; i < pages.size(); ++i) {
            auto* item = new QListWidgetItem(this);
            item->setData(kPageRole, i);
            item->setTextAlignment(Qt::AlignHCenter | Qt::AlignTop);
        }
        auto* add = new QListWidgetItem(addCardIcon(palette()), T("New sheet"), this);
        add->setData(kPageRole, kAddCard);
        add->setTextAlignment(Qt::AlignHCenter | Qt::AlignTop);
        add->setToolTip(T("Add an empty sheet (or drag an image from the pool here)"));
        add->setFlags(add->flags() & ~Qt::ItemIsDragEnabled);
    }
    for (const QJsonValue& v : pages) {
        const QJsonObject pg = v.toObject();
        const int index = pg.value(QStringLiteral("index")).toInt();
        QListWidgetItem* it = item(index);
        if (!it || index >= pages.size()) {
            continue;
        }
        const QString caption = pg.value(QStringLiteral("caption")).toString();
        if (it->text() != caption) {
            it->setText(caption);
        }
        if (index < m_thumbs.size()) {
            it->setIcon(m_thumbs.at(index));
        }
        if (pg.value(QStringLiteral("active")).toBool()) {
            if (currentItem() != it) {
                setCurrentItem(it);
            }
            it->setSelected(true);
        }
    }
}

void SheetsDock::rebuildThumbnails() {
    const int count = m_bridge->queryObject("state").value(QStringLiteral("page_count")).toInt();
    m_thumbs.clear();
    for (int i = 0; i < count; ++i) {
        m_thumbs.append(cardIcon(m_bridge->sheetThumbnail(i, kThumb * 2)));
    }
    for (int row = 0; row < this->count(); ++row) {
        QListWidgetItem* it = item(row);
        const int page = it->data(kPageRole).toInt();
        if (page >= 0 && page < m_thumbs.size()) {
            it->setIcon(m_thumbs.at(page));
        }
    }
}

void SheetsDock::changeEvent(QEvent* event) {
    QListWidget::changeEvent(event);
    if (event->type() == QEvent::PaletteChange && count() > 0) {
        QListWidgetItem* add = item(count() - 1);
        if (add->data(kPageRole).toInt() == kAddCard) {
            add->setIcon(addCardIcon(palette()));
        }
    }
}

QStringList SheetsDock::mimeTypes() const {
    return {QString::fromLatin1(kPayloadMime)};
}

QMimeData* SheetsDock::mimeData(const QList<QListWidgetItem*>& items) const {
    if (items.isEmpty() || items.first()->data(kPageRole).toInt() < 0) {
        return nullptr;
    }
    return payloadMimeData(QJsonObject{{QStringLiteral("ReorderPage"), items.first()->data(kPageRole).toInt()}});
}

void SheetsDock::startDrag(Qt::DropActions supportedActions) {
    Q_UNUSED(supportedActions);
    QListWidgetItem* it = currentItem();
    if (!it || it->data(kPageRole).toInt() < 0) {
        return;
    }
    auto* drag = new QDrag(this);
    drag->setMimeData(mimeData({it}));
    drag->setPixmap(it->icon().pixmap(64, 64));
    drag->exec(Qt::MoveAction, Qt::MoveAction);
}

void SheetsDock::dragEnterEvent(QDragEnterEvent* event) {
    if (!payloadFromMime(event->mimeData()).isEmpty()) {
        event->acceptProposedAction();
    } else {
        event->ignore();
    }
}

void SheetsDock::dragMoveEvent(QDragMoveEvent* event) {
    const QJsonObject payload = payloadFromMime(event->mimeData());
    bool add = false;
    const int page = pageAt(event->position().toPoint(), &add);
    const bool image = payload.contains(QStringLiteral("PoolImage"));
    const bool reorder = payload.contains(QStringLiteral("ReorderPage"));
    if ((add && image) || (page >= 0 && (image || reorder))) {
        event->acceptProposedAction();
    } else {
        event->ignore();
    }
}

void SheetsDock::dropEvent(QDropEvent* event) {
    const QJsonObject payload = payloadFromMime(event->mimeData());
    bool add = false;
    const int page = pageAt(event->position().toPoint(), &add);
    QJsonValue target;
    if (add) {
        target = QStringLiteral("NewPageCard");
    } else if (page >= 0) {
        target = QJsonObject{{QStringLiteral("PageCard"), page}};
    } else {
        event->ignore();
        return;
    }
    m_bridge->action("Drop", QJsonObject{{QStringLiteral("payload"), payload},
                                         {QStringLiteral("target"), target},
                                         {QStringLiteral("alt"), false}});
    event->acceptProposedAction();
}

} // namespace lumaprint
