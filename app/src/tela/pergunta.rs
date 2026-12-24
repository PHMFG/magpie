use gpui::{App, AppContext, Context, Window};
use rookery::ui::{Dialogo, Resposta};

use super::Tela;

impl Tela {
    pub(super) fn perguntar(
        &mut self,
        criar: impl FnOnce(&mut Context<Dialogo>) -> Dialogo,
        ao_confirmar: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.abrir_dialogo(
            criar,
            move |tela, resposta, janela, cx| {
                if resposta == Resposta::Confirmou {
                    ao_confirmar(tela, janela, cx);
                }
            },
            janela,
            cx,
        );
    }

    pub(super) fn abrir_dialogo(
        &mut self,
        criar: impl FnOnce(&mut Context<Dialogo>) -> Dialogo,
        ao_responder: impl Fn(&mut Self, Resposta, &mut Window, &mut Context<Self>) + 'static,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.perguntando(cx) {
            return;
        }
        for menu in [&self.menu, &self.menu_da_pasta] {
            menu.update(cx, |menu, cx| menu.fechar(janela, cx));
        }
        let dialogo = cx.new(criar);
        cx.subscribe_in(&dialogo, janela, move |tela, _, resposta, janela, cx| {
            ao_responder(tela, *resposta, janela, cx);
            tela.mostrar_a_lista_da_vez(janela, cx);
        })
        .detach();
        dialogo.update(cx, |dialogo, cx| dialogo.abrir(janela, cx));
        self.pergunta = Some(dialogo);
        self.pasta_da_pergunta = None;
        cx.notify();
    }

    pub(super) fn perguntando(&self, cx: &App) -> bool {
        self.pergunta
            .as_ref()
            .is_some_and(|dialogo| dialogo.read(cx).aberto())
    }
}
