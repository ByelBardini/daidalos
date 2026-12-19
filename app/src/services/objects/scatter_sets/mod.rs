//! Conjuntos da Dispersão: a mistura de objetos e os valores da barra, gravados
//! com um nome para o pincel repetir em qualquer mapa.

mod set;
mod store;

pub use set::{ScatterSet, ScatterSetError, ScatterSetName, SetBrush, SetObject};
pub use store::{
    InMemoryScatterSetStore, LocalScatterSetStore, ScatterSetStore, ScatterSetStoreError,
};

#[cfg(test)]
mod tests;
