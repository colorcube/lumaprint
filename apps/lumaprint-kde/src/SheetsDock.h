// The sheet list (egui "Sheet list" / page navigator): one card per sheet with a thumbnail
// and "Sheet n (assigned/total)", plus a "new sheet" card. Click selects, drag reorders,
// pool images can be dropped onto a card.
#pragma once

#include "Bridge.h"

#include <QImage>
#include <QListWidget>
#include <QTimer>

namespace lumaprint {

class SheetsDock : public QListWidget {
    Q_OBJECT
public:
    explicit SheetsDock(Bridge* bridge, QWidget* parent = nullptr);

    /// Cards in a row when the dock sits at the top or bottom, in a column otherwise.
    void setHorizontal(bool horizontal);
    /// The context menu of sheet `page` (shared with the overview of the canvas).
    static void fillPageMenu(class QMenu* menu, Bridge* bridge, int page);

protected:
    QMimeData* mimeData(const QList<QListWidgetItem*>& items) const override;
    QStringList mimeTypes() const override;
    void startDrag(Qt::DropActions supportedActions) override;
    void dragEnterEvent(QDragEnterEvent* event) override;
    void dragMoveEvent(QDragMoveEvent* event) override;
    void dropEvent(QDropEvent* event) override;
    void changeEvent(QEvent* event) override;
    void resizeEvent(QResizeEvent* event) override;

private:
    void refresh();
    void rebuildThumbnails();
    /// Card size: fixed in a column, following the dock height in a row.
    void applyCardSize(QSize size);
    QSize cardForHeight() const;
    int reservedHeight(bool scrollBar) const;
    int captionLines() const;
    void applyIcons();
    int pageAt(const QPoint& pos, bool* onAddCard = nullptr) const;

    Bridge* m_bridge;
    QString m_renderKey;
    QVector<QIcon> m_thumbs;
    QTimer m_thumbTimer;
    bool m_horizontal = false;
    QSize m_card{120, 120};
    QVector<QImage> m_sources; // rendered sheet thumbnails, m_sourcePx on the long side
    int m_sourcePx = 0;
};

} // namespace lumaprint
