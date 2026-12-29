//! Una lista que se pone al día sin parar la app: conserva las filas que siguen igual, pone unas
//! pocas al momento y el resto, poco a poco, en los fotogramas siguientes.
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    time::{Duration, Instant},
};

use gtk::{glib, prelude::*};

/// Lo que se dedica en cada fotograma a crear filas. Colocarlas cuesta otro tanto.
const SLICE: Duration = Duration::from_millis(4);

/// Quien tiene la lista: sabe hacer sus filas.
pub(crate) trait Rows: 'static {
    type Item: PartialEq;
    fn rows(&self) -> &List<Self::Item>;
    /// Lo que dice que una fila es la misma aunque cambie. Si cambia, se ve la vieja hasta tener la
    /// nueva, así que pulsar una u otra tiene que hacer lo mismo.
    fn key(item: &Self::Item) -> String;
    fn build(self: &Rc<Self>, item: &Self::Item) -> gtk::Widget;
    /// Se han puesto filas nuevas.
    fn filled(&self) {}
    /// La fila con el foco ya no está: esta ocupa su sitio, o no queda ninguna.
    fn refocus(&self, row: Option<&gtk::Widget>);
}

pub(crate) struct List<T> {
    place: gtk::Widget,
    /// Las que se ponen al momento: las que llenan una ventana alta.
    first: usize,
    /// Todas, en orden, tengan ya fila o no.
    slots: RefCell<Vec<Slot<T>>>,
    ticking: Cell<bool>,
}

struct Slot<T> {
    item: T,
    row: Option<gtk::Widget>,
    /// La fila es de antes de cambiar el elemento.
    stale: bool,
}

impl<T: PartialEq> List<T> {
    /// `place` es un `gtk::Box` o un `gtk::ListBox`.
    pub fn new(place: &impl IsA<gtk::Widget>, first: usize) -> Self {
        Self { place: place.clone().upcast(), first, slots: RefCell::default(), ticking: Cell::default() }
    }

    /// La fila de un elemento, si ya está puesta y al día.
    pub fn row(&self, index: usize) -> Option<gtk::Widget> {
        self.slots.borrow().get(index).filter(|slot| !slot.stale).and_then(|slot| slot.row.clone())
    }

    /// El número del elemento de una fila. No es el sitio de la fila si faltan otras por poner.
    pub fn index(&self, row: &impl IsA<gtk::Widget>) -> Option<usize> {
        self.slots.borrow().iter().position(|slot| slot.row.as_ref() == Some(row.upcast_ref()))
    }

    pub fn with<R>(&self, index: usize, read: impl FnOnce(&T) -> R) -> Option<R> {
        self.slots.borrow().get(index).map(|slot| read(&slot.item))
    }

    pub fn position(&self, test: impl Fn(&T) -> bool) -> Option<usize> {
        self.slots.borrow().iter().position(|slot| test(&slot.item))
    }

    /// Están puestas esta fila y las de encima, así que ya no se va a mover.
    pub fn settled(&self, index: usize) -> bool {
        self.slots.borrow().iter().take(index + 1).all(|slot| slot.row.is_some() && !slot.stale)
    }

    fn next(&self) -> Option<usize> {
        self.slots.borrow().iter().position(|slot| slot.row.is_none() || slot.stale)
    }

    fn insert(&self, row: &gtk::Widget, index: usize) {
        if let Some(list) = self.place.downcast_ref::<gtk::ListBox>() {
            let at = self.slots.borrow()[..index].iter().filter(|slot| slot.row.is_some()).count();
            list.insert(row, at as i32);
        } else if let Some(column) = self.place.downcast_ref::<gtk::Box>() {
            let before = self.slots.borrow()[..index].iter().rev().find_map(|slot| slot.row.clone());
            column.insert_child_after(row, before.as_ref());
        }
    }

    fn remove(&self, row: &gtk::Widget) {
        if let Some(list) = self.place.downcast_ref::<gtk::ListBox>() {
            list.remove(row);
        } else if let Some(column) = self.place.downcast_ref::<gtk::Box>() {
            column.remove(row);
        }
    }
}

/// Cambia los elementos. Las filas que ya no hacen falta se quitan ahora.
pub(crate) fn update<R: Rows>(owner: &Rc<R>, items: Vec<R::Item>) {
    let list = owner.rows();
    let old = list.slots.take();
    let focused = old.iter().position(|slot| slot.row.as_ref().is_some_and(|row| Some(row) == list.place.focus_child().as_ref()));
    let mut places: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, slot) in old.iter().enumerate().rev() {
        places.entry(R::key(&slot.item)).or_default().push(i);
    }
    let found: Vec<_> = items.iter().map(|item| places.get_mut(&R::key(item)).and_then(Vec::pop)).collect();
    let kept = in_order(&found);
    // El foco sigue en su fila, y si ya no está, en la que ocupa su sitio.
    let focus = focused.map(|at| kept.iter().position(|from| *from == Some(at)).unwrap_or(at.min(items.len().saturating_sub(1))));
    let mut old: Vec<_> = old.into_iter().map(Some).collect();
    let slots: Vec<_> = items
        .into_iter()
        .zip(&kept)
        .map(|(item, from)| match from.and_then(|from| old[from].take()) {
            Some(before) => Slot { stale: before.row.is_some() && (before.stale || before.item != item), row: before.row, item },
            None => Slot { item, row: None, stale: false },
        })
        .collect();
    let gone: Vec<_> = old.into_iter().flatten().filter_map(|slot| slot.row).collect();
    let height = list.place.height();
    // Antes de tocar las filas: al quitarlas, la lista puede preguntar por las demás.
    list.slots.replace(slots);
    gone.iter().for_each(|row| list.remove(row));
    if let Some(focus) = focus {
        make(owner, focus);
    }
    for _ in 0..list.first {
        let Some(next) = list.next() else { break };
        make(owner, next);
    }
    owner.filled();
    if let Some(focus) = focus
        && list.place.focus_child().is_none()
    {
        owner.refocus(list.row(focus).as_ref());
    }
    if list.next().is_none() {
        list.place.set_height_request(-1);
        return;
    }
    // Mientras se llena no encoge, para no perder por dónde iba el usuario.
    list.place.set_height_request(if gone.is_empty() { list.place.height_request() } else { height.max(list.place.height_request()) });
    if list.ticking.replace(true) {
        return;
    }
    let weak = Rc::downgrade(owner);
    // Solo corre cuando la lista está a la vista.
    list.place.add_tick_callback(move |place, _| {
        let Some(owner) = weak.upgrade() else { return glib::ControlFlow::Break };
        let list = owner.rows();
        let start = Instant::now();
        while let Some(next) = list.next() {
            if start.elapsed() > SLICE {
                owner.filled();
                return glib::ControlFlow::Continue;
            }
            make(&owner, next);
        }
        place.set_height_request(-1);
        list.ticking.set(false);
        owner.filled();
        glib::ControlFlow::Break
    });
}

/// Pone ahora las filas hasta esa, para poder ir a ella.
pub(crate) fn reach<R: Rows>(owner: &Rc<R>, index: usize) -> Option<gtk::Widget> {
    let list = owner.rows();
    while let Some(next) = list.next().filter(|next| *next <= index) {
        make(owner, next);
    }
    list.row(index)
}

fn make<R: Rows>(owner: &Rc<R>, index: usize) {
    let list = owner.rows();
    let row = match list.slots.borrow().get(index) {
        Some(slot) if slot.row.is_none() || slot.stale => owner.build(&slot.item),
        _ => return,
    };
    // Apuntada antes de ponerla: la lista pregunta enseguida por su grupo.
    let old = {
        let slot = &mut list.slots.borrow_mut()[index];
        slot.stale = false;
        slot.row.replace(row.clone())
    };
    list.insert(&row, index);
    if let Some(old) = old {
        list.remove(&old);
    }
}

/// Deja los números que forman la serie creciente más larga: las filas que no hay que mover.
fn in_order(found: &[Option<usize>]) -> Vec<Option<usize>> {
    // En `ends[n]`, dónde acaba la mejor serie de n + 1 números.
    let mut ends: Vec<usize> = vec![];
    let mut before = vec![None; found.len()];
    for (i, value) in found.iter().enumerate().filter(|(_, value)| value.is_some()) {
        let n = ends.partition_point(|end| found[*end] < *value);
        before[i] = n.checked_sub(1).map(|n| ends[n]);
        if n == ends.len() { ends.push(i) } else { ends[n] = i }
    }
    let mut kept = vec![None; found.len()];
    let mut at = ends.last().copied();
    while let Some(i) = at {
        kept[i] = found[i];
        at = before[i];
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::in_order;

    #[test]
    fn rows_that_stay() {
        let kept = |found: &[i32]| -> Vec<i32> {
            let found: Vec<_> = found.iter().map(|n| usize::try_from(*n).ok()).collect();
            in_order(&found).iter().map(|n| n.map_or(-1, |n| n as i32)).collect()
        };
        assert_eq!(kept(&[0, 1, -1, 2]), [0, 1, -1, 2]);
        assert_eq!(kept(&[3, 0, 1, 2]), [-1, 0, 1, 2], "la que se mueve se rehace, no las demás");
        assert_eq!(kept(&[1, 2, 3, 0]), [1, 2, 3, -1]);
        assert!(kept(&[]).is_empty());
    }
}
