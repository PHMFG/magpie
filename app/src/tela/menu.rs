use gpui::{App, Context, Pixels, Point, Window};
use rookery::ui::{Entrada, Icone, ItemDeMenu, Natureza};

use super::Tela;
use super::lixeira::{MOVER, TRAZER};
use crate::lugar::Lugar;

impl Tela {
    pub(super) fn abrir_menu(
        &mut self,
        ponto: Point<Pixels>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let entradas = if self.lugar == Lugar::Lixeira {
            let trazer = ItemDeMenu::novo(TRAZER)
                .icone(Icone::Desfazer)
                .ao_escolher(ligado(cx, Self::trazer_escolhidos));
            vec![trazer.into()]
        } else {
            let mover = ItemDeMenu::novo(MOVER)
                .icone(Icone::Lixeira)
                .atalho("⌫")
                .natureza(Natureza::Apagar)
                .ao_escolher(ligado(cx, Self::mover_escolhidos));
            let mut entradas = self.entradas_das_pastas(cx);
            entradas.extend([Entrada::Divisor, mover.into()]);
            entradas
        };
        self.mostrar_menu(entradas, ponto, janela, cx);
    }

    pub(super) fn mostrar_menu(
        &mut self,
        entradas: Vec<Entrada>,
        ponto: Point<Pixels>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.menu.update(cx, |menu, cx| {
            menu.trocar_entradas(entradas, cx);
            menu.abrir_em(ponto, janela, cx);
        });
    }
}

pub fn ligado(
    cx: &Context<Tela>,
    fazer: impl Fn(&mut Tela, &mut Window, &mut Context<Tela>) + 'static,
) -> impl Fn(&mut Window, &mut App) + 'static {
    let tela = cx.weak_entity();
    move |janela, cx| {
        let _a_tela_fechou = tela.update(cx, |tela, cx| fazer(tela, janela, cx));
    }
}
