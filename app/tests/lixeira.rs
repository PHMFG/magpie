#[expect(dead_code, reason = "cada teste usa uma parte do apoio")]
mod apoio;

use apoio::{Acervo, Prova};
use gpui::{MouseButton, Pixels, Point, TestAppContext, point, px};
use rookery::store::Avaliacao;

const PRIMEIRA_FOTO: Point<Pixels> = point(px(260.0), px(110.0));
const MEIO_DO_PAINEL: Point<Pixels> = point(px(600.0), px(400.0));
const LIXEIRA_NA_BARRA: Point<Pixels> = point(px(60.0), px(230.0));

fn escolher_o_primeiro(prova: &mut Prova) {
    prova.ir_ate("Itens");
    prova.teclar("home");
}

#[gpui::test]
fn delete_manda_para_a_lixeira_e_desfazer_traz_com_tudo(cx: &mut TestAppContext) {
    let (acervo, itens) = Acervo::com_fotos(&["gralha", "pega"]);
    let mut biblioteca = acervo.biblioteca();
    let pasta = biblioteca
        .criar_pasta("Pretas", None)
        .expect("a pasta é criada");
    biblioteca
        .por_na_pasta(&itens, pasta)
        .and_then(|()| biblioteca.etiquetar(&itens, &["ave"]))
        .and_then(|()| biblioteca.anotar(itens[1], "no fio"))
        .expect("os dados são gravados");
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["gralha", "pega"]);
    escolher_o_primeiro(&mut prova);
    assert_eq!(prova.escolhidos(), ["pega"]);
    prova.teclar("backspace");
    prova.esperar_itens(&["gralha"]);
    prova.esperar_texto("Status", "1 item na lixeira.");
    biblioteca
        .avaliar(&itens[..1], Avaliacao::MAIOR)
        .expect("outra mudança acontece no meio");
    prova.acionar("Desfazer");
    prova.esperar_itens(&["gralha", "pega"]);
    let leitor = biblioteca.leitor().expect("a biblioteca abre");
    let ficha = leitor.ficha(itens[1]).expect("o item voltou");
    assert_eq!(ficha.pastas, [pasta]);
    assert_eq!(ficha.etiquetas, ["ave"]);
    assert_eq!(ficha.nota, "no fio");
}

#[gpui::test]
fn desfazer_traz_o_resto_quando_um_item_ja_voltou(cx: &mut TestAppContext) {
    let (acervo, itens) = Acervo::com_fotos(&["corvo", "gralha", "pega"]);
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["corvo", "gralha", "pega"]);
    escolher_o_primeiro(&mut prova);
    prova.teclar("shift-right");
    prova.teclar("backspace");
    prova.esperar_texto("Status", "2 itens na lixeira.");
    acervo
        .biblioteca()
        .trazer_da_lixeira(&itens[1..2])
        .expect("o item volta por outro caminho");
    prova.acionar("Desfazer");
    prova.esperar_itens(&["corvo", "gralha", "pega"]);
    assert!(prova.nomes("Alert").is_empty());
}

#[gpui::test]
fn sem_nada_escolhido_nada_vai_para_a_lixeira(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.teclar("backspace");
    prova.cx.run_until_parked();
    assert_eq!(prova.itens(), ["pega"]);
    assert_eq!(
        acervo
            .biblioteca()
            .leitor()
            .and_then(|leitor| leitor.resumo())
            .map(|resumo| resumo.na_lixeira)
            .ok(),
        Some(0)
    );
}

#[gpui::test]
fn o_item_em_uso_avisa_antes_de_sair(cx: &mut TestAppContext) {
    let (acervo, itens) = Acervo::com_fotos(&["gralha", "pega"]);
    acervo.usar_em("Viagem.md", &itens[1..]);
    acervo.usar_em("Aves.md", &itens[1..]);
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["gralha", "pega"]);
    escolher_o_primeiro(&mut prova);
    prova.teclar("backspace");
    prova.esperar_texto("Dialog", "Mover 1 item para a lixeira?");
    assert_eq!(
        prova.descricoes("Dialog"),
        ["Ele aparece em 2 páginas. A lixeira não tira nada das páginas."]
    );
    prova.acionar("Cancelar");
    prova.esperar_itens(&["gralha", "pega"]);
    escolher_o_primeiro(&mut prova);
    prova.teclar("backspace");
    prova.esperar_texto("Button", "Cancelar");
    prova.acionar_no_dialogo("Mover para a lixeira");
    prova.esperar_itens(&["gralha"]);
    prova.esperar_texto("Button", "Desfazer");
}

#[gpui::test]
fn um_item_que_entra_e_outro_que_sai_junto_com_o_excluido(cx: &mut TestAppContext) {
    let (acervo, itens) = Acervo::com_fotos(&["corvo", "gralha", "pega"]);
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["corvo", "gralha", "pega"]);
    escolher_o_primeiro(&mut prova);
    acervo
        .biblioteca()
        .mandar_para_lixeira(&itens[1..2])
        .expect("outro programa exclui a gralha");
    acervo.guardar(&acervo.foto("melro"));
    prova.teclar("backspace");
    prova.esperar_itens(&["corvo", "melro"]);
}

#[gpui::test]
fn a_lixeira_mostra_o_que_saiu_e_traz_de_volta(cx: &mut TestAppContext) {
    let (acervo, itens) = Acervo::com_fotos(&["corvo", "gralha", "pega"]);
    acervo
        .biblioteca()
        .mandar_para_lixeira(&itens[..2])
        .expect("os itens vão para a lixeira");
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.acionar("Lixeira");
    prova.esperar_itens(&["corvo", "gralha"]);
    assert!(!prova.nomes("Button").contains(&"Importar".to_owned()));
    escolher_o_primeiro(&mut prova);
    prova.teclar("backspace");
    prova.acionar("Trazer de volta");
    prova.esperar_itens(&["corvo"]);
    prova.esperar_texto("Status", "1 item de volta.");
    prova.acionar("Tudo");
    prova.esperar_itens(&["gralha", "pega"]);
}

#[gpui::test]
fn a_lixeira_vazia_diz_o_prazo(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.acionar("Lixeira");
    prova.esperar("a frase", |prova| {
        prova
            .textos()
            .contains(&"O que você excluir fica aqui por 30 dias.".to_owned())
    });
}

#[gpui::test]
fn o_menu_do_item_tambem_manda_para_a_lixeira(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["gralha", "pega"]);
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["gralha", "pega"]);
    prova.clicar(MouseButton::Right, PRIMEIRA_FOTO);
    prova.escolher_no_menu("Mover para a lixeira");
    prova.esperar_itens(&["gralha"]);
}

#[gpui::test]
fn o_desfazer_continua_a_vista_durante_uma_importacao(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["gralha", "pega"]);
    let arquivos: Vec<_> = (0..40)
        .map(|numero| {
            let caminho = acervo.pasta().join(format!("{numero}.txt"));
            std::fs::write(&caminho, numero.to_string()).expect("a pasta aceita escrita");
            caminho
        })
        .collect();
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["gralha", "pega"]);
    prova.acionar("Importar");
    prova.cx.simulate_path_prompt_response(|_| Some(arquivos));
    prova.andar_ate("Status", "Guardando 8 de 40");
    prova.ir_ate_sem_andar("Itens");
    prova.teclar_sem_andar("home");
    prova.teclar_sem_andar("backspace");
    prova.andar_ate("Status", "1 item na lixeira.");
    prova.cx.run_until_parked();
    assert_eq!(prova.nomes("Status"), ["1 item na lixeira."]);
    prova.esperar_texto("Status", "40 arquivos guardados.");
}

#[gpui::test]
fn arrastar_para_a_lixeira_leva_a_foto_pega_mesmo_que_a_lista_mude(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["gralha", "pega"]);
    let corvo = acervo.foto("corvo");
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["gralha", "pega"]);
    prova.acionar("Importar");
    prova.apertar(PRIMEIRA_FOTO);
    for passo in [10.0, 20.0, 30.0] {
        prova.arrastar_ate(PRIMEIRA_FOTO + point(px(passo), px(passo)));
    }
    prova.responder_escolha(Some(vec![corvo]));
    prova.esperar_itens(&["corvo", "gralha", "pega"]);
    prova.arrastar_ate(LIXEIRA_NA_BARRA);
    prova.largar(LIXEIRA_NA_BARRA);
    prova.esperar("um item a menos", |prova| prova.itens().len() == 2);
    assert_eq!(prova.itens(), ["corvo", "gralha"]);
}

#[gpui::test]
fn soltar_arquivos_na_lixeira_nao_guarda_nada(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let corvo = acervo.foto("corvo");
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.soltar(LIXEIRA_NA_BARRA, &[corvo]);
    prova.esperar_texto("Status", "A lixeira só recebe itens da biblioteca.");
    assert_eq!(prova.itens(), ["pega"]);
}

#[gpui::test]
fn soltar_com_a_lixeira_aberta_leva_para_a_entrada(cx: &mut TestAppContext) {
    let (acervo, itens) = Acervo::com_fotos(&["gralha", "pega"]);
    acervo
        .biblioteca()
        .mandar_para_lixeira(&itens[..1])
        .expect("o item vai para a lixeira");
    let corvo = acervo.foto("corvo");
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.acionar("Lixeira");
    prova.esperar_itens(&["gralha"]);
    prova.soltar(MEIO_DO_PAINEL, &[corvo]);
    prova.esperar_itens(&["corvo", "pega"]);
}
