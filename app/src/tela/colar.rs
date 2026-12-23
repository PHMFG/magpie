use gpui::{ClipboardEntry, ClipboardItem, Context, Window};
use rookery::store::PastaId;
use rookery::ui::Aviso;

use super::Tela;
use super::chegada::Chegada;
use crate::colagem::{ImagemColada, guardar_imagem};

impl Tela {
    pub(super) fn colar(&mut self, janela: &mut Window, cx: &mut Context<Self>) {
        match cx.read_from_clipboard().and_then(o_que_guardar) {
            Some(chegada) => self.receber(chegada, self.lugar.destino(), janela, cx),
            None => {
                let aviso = Aviso::novo("Não há imagem nem arquivo para colar.");
                self.avisar(aviso, janela, cx);
            }
        }
    }

    pub(super) fn guardar_colada(
        &mut self,
        imagem: ImagemColada,
        destino: Option<PastaId>,
        janela: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.gravar(
            janela,
            cx,
            move |biblioteca| guardar_imagem(biblioteca, &imagem, destino),
            |tela, _, janela, cx| tela.avisar(Aviso::novo("Imagem guardada."), janela, cx),
        );
    }
}

fn o_que_guardar(copiado: ClipboardItem) -> Option<Chegada> {
    copiado.into_entries().find_map(|entrada| match entrada {
        ClipboardEntry::ExternalPaths(caminhos) => {
            Some(Chegada::Arquivos(caminhos.paths().to_vec()))
        }
        ClipboardEntry::Image(imagem) => Some(Chegada::Imagem(ImagemColada {
            extensao: imagem.format.extension(),
            bytes: imagem.bytes,
        })),
        ClipboardEntry::String(_) => None,
    })
}
