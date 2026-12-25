// The image pool (egui "Image pool" dock): thumbnails with name, size, bit depth and usage;
// drag onto the canvas or the sheet list, double-click to place, context menu for actions.
#pragma once

#include "Bridge.h"

#include <QHash>
#include <QListWidget>
#include <QWidget>

class QCheckBox;
class QPushButton;

namespace lumaprint {

class PoolList;

class PoolDock : public QWidget {
    Q_OBJECT
public:
    explicit PoolDock(Bridge* bridge, QWidget* parent = nullptr);

    /// Icon grid when the dock sits at the top or bottom, list otherwise.
    void setHorizontal(bool horizontal);

signals:
    void addRequested();
    void importRequested(const QStringList& paths);
    void cropRequested(quint64 imageId);

private:
    void refresh();
    void showContextMenu(const QPoint& pos);
    quint64 idAt(int row) const;

    Bridge* m_bridge;
    PoolList* m_list;
    QCheckBox* m_unplacedOnly;
    QPushButton* m_distribute;
    QHash<quint64, QIcon> m_thumbs;
};

/// The list widget of the pool with LumaPrint drag payloads.
class PoolList : public QListWidget {
    Q_OBJECT
public:
    explicit PoolList(Bridge* bridge, QWidget* parent = nullptr);
    void enableDragAndDrop();

signals:
    void importRequested(const QStringList& paths);

protected:
    QMimeData* mimeData(const QList<QListWidgetItem*>& items) const override;
    QStringList mimeTypes() const override;
    void dragEnterEvent(QDragEnterEvent* event) override;
    void dragMoveEvent(QDragMoveEvent* event) override;
    void dropEvent(QDropEvent* event) override;
    void startDrag(Qt::DropActions supportedActions) override;

private:
    Bridge* m_bridge;
};

} // namespace lumaprint
