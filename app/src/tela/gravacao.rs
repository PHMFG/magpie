use gpui::{AppContext, Context, Task, Window};
use rookery::store::{Biblioteca, Erro};
use rookery::ui::Aviso;

use super::Tela;
use crate::endereco::autor;

impl Tela {
    pub(super) fn gravar<T: Send + 'static>(
        &mut self,
        janela: &mut Window,
        cx: &mut Context<Self>,
        trabalho: impl FnOnce(&mut Biblioteca) -> Result<T, Erro> + Send + 'static,
        depois: impl FnOnce(&mut Self, T, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let Some(pasta) = self.pasta.clone() else {
            return;
        };
        let anterior = std::mem::replace(&mut self.gravacao, Task::ready(()));
        self.gravacao = cx.spawn_in(janela, async move |tela, cx| {
            anterior.await;
            let gravando =
                cx.background_spawn(
                    async move { trabalho(&mut Biblioteca::abrir(&*pasta, autor())?) },
                );
            let gravou = gravando.await;
            let _a_janela_fechou = tela.update_in(cx, |tela, janela, cx| {
                match gravou {
                    Ok(feito) => depois(tela, feito, janela, cx),
                    Err(erro) => tela.avisar(Aviso::erro(erro.to_string()), janela, cx),
                }
                tela.reler(janela, cx);
            });
        });
    }
}
