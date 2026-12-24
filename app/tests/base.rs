#[expect(dead_code, reason = "cada teste usa uma parte do apoio")]
mod apoio;

use apoio::Acervo;
use gpui::TestAppContext;
use rookery::store::Erro;

#[gpui::test]
fn escolher_arquivos_na_primeira_tela_cria_a_biblioteca_com_eles(cx: &mut TestAppContext) {
    let acervo = Acervo::vazio();
    let pega = acervo.foto("pega");
    let mut prova = acervo.abrir(cx);
    prova.esperar_texto("Button", "Escolher arquivos");
    prova.acionar("Escolher arquivos");
    assert!(acervo.endereco().achar().is_none());
    prova.responder_escolha(Some(vec![pega]));
    prova.esperar_itens(&["pega"]);
    assert!(acervo.endereco().achar().is_some());
}

#[gpui::test]
fn desistir_da_escolha_na_primeira_tela_nao_cria_nada(cx: &mut TestAppContext) {
    let acervo = Acervo::vazio();
    let mut prova = acervo.abrir(cx);
    prova.esperar_texto("Button", "Escolher arquivos");
    prova.acionar("Escolher arquivos");
    prova.responder_escolha(None);
    assert!(acervo.endereco().achar().is_none());
    prova.esperar_texto("Button", "Escolher arquivos");
}

#[gpui::test]
fn o_mosaico_mostra_as_fotos_sem_a_extensao_no_nome(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["gralha", "pega"]);
    acervo.abrir(cx).esperar_itens(&["gralha", "pega"]);
}

#[gpui::test]
fn um_arquivo_sem_previa_tambem_tem_nome(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let estranho = acervo.pasta().join("receita.xyz");
    std::fs::write(&estranho, "sal").expect("a pasta temporária aceita escrita");
    acervo.guardar(&estranho);
    acervo.abrir(cx).esperar_itens(&["pega", "receita"]);
}

#[gpui::test]
fn a_pasta_escolhida_mostra_so_o_que_esta_nela(cx: &mut TestAppContext) {
    let (acervo, itens) = Acervo::com_fotos(&["gralha", "pega"]);
    let mut biblioteca = acervo.biblioteca();
    let pasta = biblioteca
        .criar_pasta("Pretas", None)
        .expect("a pasta é criada");
    biblioteca
        .por_na_pasta(&itens[..1], pasta)
        .expect("o item entra na pasta");
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["gralha", "pega"]);
    prova.acionar("Pretas");
    prova.esperar_itens(&["gralha"]);
}

#[gpui::test]
fn o_nome_trocado_por_outro_programa_aparece(cx: &mut TestAppContext) {
    let (acervo, itens) = Acervo::com_fotos(&["gralha", "pega"]);
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["gralha", "pega"]);
    acervo
        .biblioteca()
        .renomear(itens[0], "corvo.png")
        .expect("o item muda de nome");
    prova.acionar("Tudo");
    prova.esperar_itens(&["corvo", "pega"]);
}

#[gpui::test]
fn a_biblioteca_que_sumiu_diz_o_que_fazer(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let pasta = acervo.endereco().achar().expect("a biblioteca foi criada");
    std::fs::rename(&pasta, acervo.pasta().join("outro lugar")).expect("a pasta muda de nome");
    let mut prova = acervo.abrir(cx);
    prova.esperar_texto("Button", "Procurar a biblioteca");
    assert!(!pasta.exists());
}

#[gpui::test]
fn a_biblioteca_sem_o_banco_diz_o_que_fazer_e_nao_recomeca_vazia(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let pasta = acervo.endereco().achar().expect("a biblioteca foi criada");
    acervo.perder_o_banco();
    let mut prova = acervo.abrir(cx);
    prova.esperar_texto("Button", "Procurar a biblioteca");
    let erro = Erro::BancoPerdido {
        caminho: pasta.join("rookery.db"),
    };
    let textos = prova.textos();
    assert!(textos.contains(&erro.o_que_houve()), "{textos:?}");
    assert!(
        textos.contains(&erro.proximo_passo().to_owned()),
        "{textos:?}"
    );
    assert!(matches!(
        acervo.endereco().criar(),
        Err(Erro::BancoPerdido { .. })
    ));
    assert!(!pasta.join("rookery.db").exists());
}

#[gpui::test]
fn a_escolha_continua_quando_outro_programa_muda_a_lista(cx: &mut TestAppContext) {
    let (acervo, itens) = Acervo::com_fotos(&["corvo", "gralha", "pega"]);
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["corvo", "gralha", "pega"]);
    prova.ir_ate("Itens");
    prova.teclar("end");
    assert_eq!(prova.escolhidos(), ["corvo"]);
    acervo
        .biblioteca()
        .mandar_para_lixeira(&itens[2..])
        .expect("o item vai para a lixeira");
    prova.acionar("Tudo");
    prova.esperar_itens(&["corvo", "gralha"]);
    assert_eq!(prova.escolhidos(), ["corvo"]);
}

#[gpui::test]
fn a_barra_recolhida_tem_como_voltar(cx: &mut TestAppContext) {
    let (acervo, _) = Acervo::com_fotos(&["pega"]);
    let mut prova = acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.acionar("Esconder a barra");
    prova.esperar_texto("Button", "Mostrar a barra");
    prova.acionar("Mostrar a barra");
    prova.esperar("a barra volta", |prova| {
        !prova
            .nomes("Button")
            .contains(&"Mostrar a barra".to_owned())
    });
}
