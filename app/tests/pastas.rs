#[expect(dead_code, reason = "cada teste usa uma parte do apoio")]
mod apoio;

use apoio::{Acervo, Prova};
use gpui::{
    Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, PlatformInput, Point,
    TestAppContext, point, px,
};
use rookery::store::{Consulta, ItemId, PastaId};

const PRIMEIRA_FOTO: Point<Pixels> = point(px(260.0), px(110.0));
const PRIMEIRA_PASTA: Point<Pixels> = point(px(60.0), px(300.0));
const SEGUNDA_PASTA: Point<Pixels> = point(px(60.0), px(330.0));
const MEIO_DO_PAINEL: Point<Pixels> = point(px(600.0), px(400.0));

struct Estante {
    acervo: Acervo,
    itens: Vec<ItemId>,
}

impl Estante {
    fn com_fotos(nomes: &[&str]) -> Self {
        let (acervo, itens) = Acervo::com_fotos(nomes);
        Self { acervo, itens }
    }

    fn pasta(&self, nome: &str, mae: Option<PastaId>, itens: &[ItemId]) -> PastaId {
        let mut biblioteca = self.acervo.biblioteca();
        let pasta = biblioteca.criar_pasta(nome, mae).expect("a pasta é criada");
        if !itens.is_empty() {
            biblioteca
                .por_na_pasta(itens, pasta)
                .expect("os itens entram na pasta");
        }
        pasta
    }

    fn pastas_de(&self, item: ItemId) -> Vec<PastaId> {
        self.acervo
            .biblioteca()
            .leitor()
            .and_then(|leitor| leitor.ficha(item))
            .expect("o item existe")
            .pastas
    }

    fn pastas_do(&self, nome: &str) -> Vec<PastaId> {
        let biblioteca = self.acervo.biblioteca();
        let leitor = biblioteca.leitor().expect("a biblioteca responde");
        let itens = leitor
            .identificadores(&Consulta::default())
            .expect("a biblioteca responde");
        itens
            .into_iter()
            .map(|item| leitor.ficha(item).expect("o item existe"))
            .find(|ficha| ficha.nome == nome)
            .expect("há um item com esse nome")
            .pastas
    }

    fn nomes_das_pastas(&self) -> Vec<String> {
        self.acervo
            .biblioteca()
            .leitor()
            .and_then(|leitor| leitor.pastas())
            .expect("a biblioteca responde")
            .into_iter()
            .map(|pasta| pasta.nome)
            .collect()
    }

    fn na_lixeira(&self) -> usize {
        self.acervo
            .biblioteca()
            .leitor()
            .and_then(|leitor| leitor.resumo())
            .expect("a biblioteca responde")
            .na_lixeira
    }
}

fn escolher_o_primeiro(prova: &mut Prova) {
    prova.ir_ate("Itens");
    prova.teclar("home");
}

fn escrever_pasta_nova_para_o_primeiro(prova: &mut Prova, nome: &str) {
    escolher_o_primeiro(prova);
    prova.teclar("f");
    prova.escolher_no_menu("Nova pasta");
    prova.esperar_texto("Dialog", "Nova pasta");
    prova.cx.simulate_input(nome);
}

fn clicar_sem_andar(prova: &mut Prova, onde: Point<Pixels>) {
    let aperto = MouseDownEvent {
        button: MouseButton::Left,
        position: onde,
        modifiers: Modifiers::default(),
        click_count: 1,
        first_mouse: false,
    };
    let soltura = MouseUpEvent {
        button: MouseButton::Left,
        position: onde,
        modifiers: Modifiers::default(),
        click_count: 1,
    };
    prova.cx.update(|janela, cx| {
        janela.dispatch_event(PlatformInput::MouseDown(aperto), cx);
        janela.dispatch_event(PlatformInput::MouseUp(soltura), cx);
    });
}

fn arrastar(prova: &mut Prova, de: Point<Pixels>, ate: Point<Pixels>, modificadores: Modifiers) {
    prova.apertar(de);
    for passo in [10.0, 20.0, 30.0] {
        prova.arrastar_ate(de + point(px(passo), px(passo)));
    }
    prova.arrastar_ate(ate);
    prova.largar_com(ate, modificadores);
}

#[gpui::test]
fn criar_pasta_pela_barra_pede_o_nome(cx: &mut TestAppContext) {
    let estante = Estante::com_fotos(&["pega"]);
    let mut prova = estante.acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.acionar("Nova pasta");
    prova.esperar_texto("Dialog", "Nova pasta");
    prova.cx.simulate_input("Aves");
    prova.teclar("enter");
    prova.esperar_texto("Button", "Aves");
    assert_eq!(estante.nomes_das_pastas(), ["Aves"]);
}

#[gpui::test]
fn apagar_uma_letra_do_nome_so_apaga_a_letra(cx: &mut TestAppContext) {
    let estante = Estante::com_fotos(&["gralha", "pega"]);
    let mut prova = estante.acervo.abrir(cx);
    prova.esperar_itens(&["gralha", "pega"]);
    escolher_o_primeiro(&mut prova);
    prova.teclar("cmd-shift-n");
    prova.esperar_texto("Dialog", "Nova pasta");
    prova.cx.simulate_input("Avess");
    prova.teclar("backspace");
    prova.teclar("enter");
    prova.esperar_texto("Button", "Aves");
    assert_eq!(prova.itens(), ["gralha", "pega"]);
    assert_eq!(estante.na_lixeira(), 0);
}

#[gpui::test]
fn com_uma_pergunta_aberta_a_tecla_de_apagar_nao_leva_a_foto(cx: &mut TestAppContext) {
    let estante = Estante::com_fotos(&["gralha", "pega"]);
    let mut prova = estante.acervo.abrir(cx);
    prova.esperar_itens(&["gralha", "pega"]);
    escolher_o_primeiro(&mut prova);
    prova.teclar("cmd-shift-n");
    prova.ir_ate("Cancelar");
    prova.teclar("backspace");
    prova.teclar("enter");
    prova.esperar("a pergunta fechou", |prova| {
        prova.nomes("Dialog").is_empty()
    });
    assert_eq!(prova.itens(), ["gralha", "pega"]);
    assert_eq!(estante.na_lixeira(), 0);
}

#[gpui::test]
fn a_letra_f_no_nome_da_pasta_so_escreve(cx: &mut TestAppContext) {
    let estante = Estante::com_fotos(&["pega"]);
    let mut prova = estante.acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    escolher_o_primeiro(&mut prova);
    prova.teclar("cmd-shift-n");
    prova.esperar_texto("Dialog", "Nova pasta");
    prova.cx.simulate_input("f");
    prova.teclar("enter");
    prova.esperar_texto("Button", "f");
    assert!(prova.nomes("MenuItem").is_empty());
}

#[gpui::test]
fn a_tecla_f_adiciona_o_item_a_uma_pasta(cx: &mut TestAppContext) {
    let estante = Estante::com_fotos(&["gralha", "pega"]);
    let aves = estante.pasta("Aves", None, &[]);
    let mut prova = estante.acervo.abrir(cx);
    prova.esperar_itens(&["gralha", "pega"]);
    escolher_o_primeiro(&mut prova);
    prova.teclar("f");
    prova.escolher_no_menu("Aves");
    prova.esperar_texto("Status", "1 item adicionado a Aves.");
    assert_eq!(estante.pastas_de(estante.itens[1]), [aves]);
    assert!(estante.pastas_de(estante.itens[0]).is_empty());
    prova.esperar("a contagem", |prova| {
        prova.valor("Button", "Aves") == Some("1".into())
    });
    prova.acionar("Desfazer");
    prova.esperar("a contagem volta", |prova| {
        prova.valor("Button", "Aves") == Some("0".into())
    });
    assert!(estante.pastas_de(estante.itens[1]).is_empty());
}

#[gpui::test]
fn a_pasta_criada_pelo_item_ja_nasce_com_ele(cx: &mut TestAppContext) {
    let estante = Estante::com_fotos(&["pega"]);
    let mut prova = estante.acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    escolher_o_primeiro(&mut prova);
    prova.teclar("f");
    prova.escolher_no_menu("Nova pasta");
    prova.esperar_texto("Dialog", "Nova pasta");
    prova.cx.simulate_input("Aves");
    prova.teclar("enter");
    prova.esperar_texto("Status", "1 item adicionado a Aves.");
    assert_eq!(estante.pastas_de(estante.itens[0]).len(), 1);
}

#[gpui::test]
fn a_pasta_nova_recebe_o_item_da_pergunta_mesmo_se_a_escolha_muda(cx: &mut TestAppContext) {
    let estante = Estante::com_fotos(&["gralha", "pega"]);
    let mut prova = estante.acervo.abrir(cx);
    prova.esperar_itens(&["gralha", "pega"]);
    escrever_pasta_nova_para_o_primeiro(&mut prova, "Aves");
    prova.teclar_sem_andar("enter");
    prova.teclar_sem_andar("right");
    prova.esperar_texto("Status", "1 item adicionado a Aves.");
    assert_eq!(estante.pastas_de(estante.itens[1]).len(), 1);
    assert!(estante.pastas_de(estante.itens[0]).is_empty());
}

#[gpui::test]
fn a_pasta_nova_recebe_o_item_mesmo_se_a_pessoa_abre_outro_lugar(cx: &mut TestAppContext) {
    let estante = Estante::com_fotos(&["gralha", "pega"]);
    estante.pasta("Outra", None, &[]);
    let mut prova = estante.acervo.abrir(cx);
    prova.esperar_itens(&["gralha", "pega"]);
    escrever_pasta_nova_para_o_primeiro(&mut prova, "Aves");
    prova.teclar_sem_andar("enter");
    clicar_sem_andar(&mut prova, PRIMEIRA_PASTA);
    prova.esperar_texto("Status", "1 item adicionado a Aves.");
    assert_eq!(estante.pastas_de(estante.itens[1]).len(), 1);
    prova.esperar_itens(&[]);
}

#[gpui::test]
fn mover_para_a_pasta_nova_nao_tira_da_aberta_quem_nao_foi_escolhido(cx: &mut TestAppContext) {
    let estante = Estante::com_fotos(&["gralha", "pega"]);
    let aves = estante.pasta("Aves", None, &estante.itens);
    let mut prova = estante.acervo.abrir(cx);
    prova.esperar_itens(&["gralha", "pega"]);
    prova.acionar("Aves");
    prova.esperar_texto("Button", "Ações da pasta");
    prova.clicar(MouseButton::Right, PRIMEIRA_FOTO);
    prova.escolher_no_menu("Mover para a pasta");
    prova.escolher_no_menu("Nova pasta");
    prova.esperar_texto("Dialog", "Nova pasta");
    prova.cx.simulate_input("Destino");
    prova.teclar_sem_andar("enter");
    prova.teclar_sem_andar("right");
    prova.esperar_texto("Status", "1 item movido para Destino.");
    assert_eq!(estante.pastas_de(estante.itens[0]), [aves]);
    assert!(!estante.pastas_de(estante.itens[1]).contains(&aves));
}

#[gpui::test]
fn o_aviso_diz_o_nome_da_pasta_como_ele_foi_guardado(cx: &mut TestAppContext) {
    let estante = Estante::com_fotos(&["pega"]);
    let mut prova = estante.acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    escrever_pasta_nova_para_o_primeiro(&mut prova, "  Pa\u{301}ssaros   do  sul ");
    prova.teclar("enter");
    prova.esperar_texto("Status", "1 item adicionado a Pássaros do sul.");
    assert_eq!(estante.nomes_das_pastas(), ["Pássaros do sul"]);
}

#[gpui::test]
fn adicionar_mantem_a_escolha_quando_outro_item_saiu_ao_mesmo_tempo(cx: &mut TestAppContext) {
    let estante = Estante::com_fotos(&["corvo", "gralha", "pega"]);
    estante.pasta("Aves", None, &[]);
    let mut prova = estante.acervo.abrir(cx);
    prova.esperar_itens(&["corvo", "gralha", "pega"]);
    escolher_o_primeiro(&mut prova);
    estante
        .acervo
        .biblioteca()
        .mandar_para_lixeira(&estante.itens[1..2])
        .expect("o item vai para a lixeira");
    prova.teclar("f");
    prova.escolher_no_menu("Aves");
    prova.esperar_texto("Status", "1 item adicionado a Aves.");
    prova.esperar_itens(&["corvo", "pega"]);
    assert_eq!(prova.escolhidos(), ["pega"]);
}

#[gpui::test]
fn quando_so_parte_dos_escolhidos_sai_o_que_fica_continua_escolhido(cx: &mut TestAppContext) {
    let estante = Estante::com_fotos(&["corvo", "gralha", "pega"]);
    let aves = estante.pasta("Aves", None, &[]);
    let mut prova = estante.acervo.abrir(cx);
    prova.esperar_itens(&["corvo", "gralha", "pega"]);
    prova.acionar("Entrada");
    escolher_o_primeiro(&mut prova);
    prova.teclar("shift-right");
    prova.teclar("f");
    prova.ir_no_menu_ate("Aves");
    prova.teclar_sem_andar("enter");
    prova.andar_ate("Status", "2 itens adicionados a Aves.");
    estante
        .acervo
        .biblioteca()
        .tirar_da_pasta(&estante.itens[1..2], aves)
        .expect("a pasta existe");
    prova.esperar_itens(&["corvo", "gralha"]);
    assert_eq!(prova.escolhidos(), ["gralha"]);
}

#[gpui::test]
fn a_pergunta_de_apagar_nao_toma_o_lugar_da_que_a_pessoa_abriu(cx: &mut TestAppContext) {
    let estante = Estante::com_fotos(&["pega"]);
    estante.pasta("Aves", None, &estante.itens);
    let mut prova = estante.acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.clicar(MouseButton::Right, PRIMEIRA_PASTA);
    prova.ir_no_menu_ate("Apagar a pasta");
    prova.teclar_sem_andar("enter");
    prova.teclar_sem_andar("cmd-shift-n");
    prova.esperar_texto("Dialog", "Nova pasta");
    prova.cx.simulate_input("Pretas");
    prova.teclar("enter");
    prova.esperar_texto("Button", "Pretas");
    assert!(prova.nomes("AlertDialog").is_empty());
    assert_eq!(estante.nomes_das_pastas(), ["Aves", "Pretas"]);
}

#[gpui::test]
fn arrastar_de_uma_pasta_para_outra_move_e_com_option_mantem_nas_duas(cx: &mut TestAppContext) {
    let estante = Estante::com_fotos(&["gralha", "pega"]);
    let aves = estante.pasta("Aves", None, &estante.itens);
    let cartazes = estante.pasta("Cartazes", None, &[]);
    let mut prova = estante.acervo.abrir(cx);
    prova.esperar_itens(&["gralha", "pega"]);
    prova.acionar("Aves");
    prova.esperar_texto("Button", "Ações da pasta");
    arrastar(&mut prova, PRIMEIRA_FOTO, SEGUNDA_PASTA, Modifiers::alt());
    prova.esperar_texto("Status", "1 item adicionado a Cartazes.");
    assert_eq!(estante.pastas_de(estante.itens[1]), [aves, cartazes]);
    assert_eq!(prova.itens(), ["gralha", "pega"]);
    prova.clicar(MouseButton::Left, PRIMEIRA_FOTO);
    arrastar(
        &mut prova,
        PRIMEIRA_FOTO,
        SEGUNDA_PASTA,
        Modifiers::default(),
    );
    prova.esperar_itens(&["gralha"]);
    assert_eq!(estante.pastas_de(estante.itens[1]), [cartazes]);
}

#[gpui::test]
fn tirar_da_pasta_aberta_deixa_o_item_na_outra(cx: &mut TestAppContext) {
    let estante = Estante::com_fotos(&["gralha", "pega"]);
    estante.pasta("Aves", None, &estante.itens);
    let pretas = estante.pasta("Pretas", None, &estante.itens);
    let mut prova = estante.acervo.abrir(cx);
    prova.esperar_itens(&["gralha", "pega"]);
    prova.acionar("Aves");
    prova.esperar_texto("Button", "Ações da pasta");
    prova.clicar(MouseButton::Right, PRIMEIRA_FOTO);
    prova.escolher_no_menu("Tirar de Aves");
    prova.esperar_itens(&["gralha"]);
    prova.esperar_texto("Status", "1 item tirado de Aves.");
    assert_eq!(estante.pastas_de(estante.itens[1]), [pretas]);
    prova.acionar("Desfazer");
    prova.esperar_itens(&["gralha", "pega"]);
}

#[gpui::test]
fn apagar_a_pasta_mantem_os_itens_e_desfazer_a_traz(cx: &mut TestAppContext) {
    let estante = Estante::com_fotos(&["gralha", "pega"]);
    let mae = estante.pasta("Referências", None, &[]);
    let filha = estante.pasta("Pássaros", Some(mae), &estante.itens);
    let mut prova = estante.acervo.abrir(cx);
    prova.esperar_itens(&["gralha", "pega"]);
    prova.clicar(MouseButton::Right, PRIMEIRA_PASTA);
    prova.escolher_no_menu("Apagar a pasta");
    prova.esperar_texto("AlertDialog", "Apagar a pasta Referências?");
    assert_eq!(
        prova.descricoes("AlertDialog"),
        ["Ela tem 2 itens e 1 pasta dentro, que sai junto."]
    );
    assert!(
        prova
            .textos()
            .contains(&"Os itens continuam em Tudo e nas outras pastas.".to_owned())
    );
    prova.acionar_no_dialogo("Apagar a pasta");
    prova.esperar_texto("Status", "Pasta Referências apagada.");
    assert!(estante.nomes_das_pastas().is_empty());
    assert_eq!(estante.na_lixeira(), 0);
    assert_eq!(prova.itens(), ["gralha", "pega"]);
    prova.acionar("Desfazer");
    prova.esperar_texto("Button", "Pássaros");
    assert_eq!(estante.pastas_de(estante.itens[0]), [filha]);
}

#[gpui::test]
fn apagar_a_pasta_com_os_itens_manda_para_a_lixeira(cx: &mut TestAppContext) {
    let estante = Estante::com_fotos(&["gralha", "pega"]);
    estante.pasta("Aves", None, &estante.itens[..1]);
    let mut prova = estante.acervo.abrir(cx);
    prova.esperar_itens(&["gralha", "pega"]);
    prova.acionar("Aves");
    prova.esperar_itens(&["gralha"]);
    prova.acionar("Ações da pasta");
    prova.escolher_no_menu("Apagar a pasta");
    prova.esperar_texto("AlertDialog", "Apagar a pasta Aves?");
    prova.ir_ate("O que fazer com os itens");
    prova.teclar("right");
    prova.acionar_no_dialogo("Apagar a pasta");
    prova.esperar_texto("Status", "Pasta Aves apagada, 1 item na lixeira.");
    prova.esperar_itens(&["pega"]);
    assert_eq!(estante.na_lixeira(), 1);
    prova.acionar("Desfazer");
    prova.esperar_itens(&["gralha", "pega"]);
    assert_eq!(estante.na_lixeira(), 0);
}

#[gpui::test]
fn o_arquivo_solto_ao_apagar_a_pasta_aberta_nao_sai_com_ela(cx: &mut TestAppContext) {
    let estante = Estante::com_fotos(&["gralha", "pega"]);
    estante.pasta("Aves", None, &estante.itens[..1]);
    let corvo = estante.acervo.foto("corvo");
    let mut prova = estante.acervo.abrir(cx);
    prova.esperar_itens(&["gralha", "pega"]);
    prova.acionar("Aves");
    prova.esperar_itens(&["gralha"]);
    prova.acionar("Ações da pasta");
    prova.escolher_no_menu("Apagar a pasta");
    prova.esperar_texto("AlertDialog", "Apagar a pasta Aves?");
    prova.soltar(MEIO_DO_PAINEL, &[corvo]);
    prova.esperar_texto("Status", "1 arquivo guardado na Entrada.");
    prova.ir_ate("O que fazer com os itens");
    prova.teclar("right");
    prova.acionar_no_dialogo("Apagar a pasta");
    prova.esperar_texto("Status", "Pasta Aves apagada, 1 item na lixeira.");
    prova.esperar_itens(&["corvo", "pega"]);
}

#[gpui::test]
fn o_arquivo_solto_ao_apagar_a_mae_da_pasta_aberta_nao_sai_com_ela(cx: &mut TestAppContext) {
    let estante = Estante::com_fotos(&["gralha"]);
    let mae = estante.pasta("Referências", None, &[]);
    estante.pasta("Aves", Some(mae), &estante.itens);
    let corvo = estante.acervo.foto("corvo");
    let mut prova = estante.acervo.abrir(cx);
    prova.esperar_itens(&["gralha"]);
    prova.acionar("Aves");
    prova.clicar(MouseButton::Right, PRIMEIRA_PASTA);
    prova.escolher_no_menu("Apagar a pasta");
    prova.esperar_texto("AlertDialog", "Apagar a pasta Referências?");
    prova.soltar(MEIO_DO_PAINEL, &[corvo]);
    prova.esperar_texto("Status", "1 arquivo guardado na Entrada.");
    assert!(estante.pastas_do("corvo.png").is_empty());
}

#[gpui::test]
fn o_arquivo_solto_ao_apagar_outra_pasta_entra_na_aberta(cx: &mut TestAppContext) {
    let estante = Estante::com_fotos(&["gralha"]);
    estante.pasta("Aves", None, &[]);
    let voo = estante.pasta("Voo", None, &estante.itens);
    let corvo = estante.acervo.foto("corvo");
    let mut prova = estante.acervo.abrir(cx);
    prova.esperar_itens(&["gralha"]);
    prova.acionar("Voo");
    prova.clicar(MouseButton::Right, PRIMEIRA_PASTA);
    prova.escolher_no_menu("Apagar a pasta");
    prova.esperar_texto("AlertDialog", "Apagar a pasta Aves?");
    prova.soltar(MEIO_DO_PAINEL, &[corvo]);
    prova.esperar_texto("Status", "1 arquivo guardado.");
    assert_eq!(estante.pastas_do("corvo.png"), [voo]);
}

#[gpui::test]
fn desistir_de_apagar_volta_a_guardar_na_pasta_aberta(cx: &mut TestAppContext) {
    let estante = Estante::com_fotos(&["gralha"]);
    let aves = estante.pasta("Aves", None, &estante.itens);
    let corvo = estante.acervo.foto("corvo");
    let mut prova = estante.acervo.abrir(cx);
    prova.esperar_itens(&["gralha"]);
    prova.acionar("Aves");
    prova.acionar("Ações da pasta");
    prova.escolher_no_menu("Apagar a pasta");
    prova.esperar_texto("AlertDialog", "Apagar a pasta Aves?");
    prova.acionar("Cancelar");
    prova.soltar(MEIO_DO_PAINEL, &[corvo]);
    prova.esperar_itens(&["corvo", "gralha"]);
    assert_eq!(estante.pastas_do("corvo.png"), [aves]);
}

#[gpui::test]
fn o_aviso_diz_a_pasta_quando_ela_nao_e_a_aberta(cx: &mut TestAppContext) {
    let estante = Estante::com_fotos(&["gralha"]);
    let aves = estante.pasta("Aves", None, &[]);
    let corvo = estante.acervo.foto("corvo");
    let mut prova = estante.acervo.abrir(cx);
    prova.esperar_itens(&["gralha"]);
    prova.soltar(PRIMEIRA_PASTA, &[corvo]);
    prova.esperar_texto("Status", "1 arquivo guardado em Aves.");
    assert_eq!(estante.pastas_do("corvo.png"), [aves]);
}

#[gpui::test]
fn desfazer_de_apagar_traz_o_resto_quando_um_item_ja_voltou(cx: &mut TestAppContext) {
    let estante = Estante::com_fotos(&["corvo", "gralha", "pega"]);
    let aves = estante.pasta("Aves", None, &estante.itens);
    let mut prova = estante.acervo.abrir(cx);
    prova.esperar_itens(&["corvo", "gralha", "pega"]);
    prova.clicar(MouseButton::Right, PRIMEIRA_PASTA);
    prova.escolher_no_menu("Apagar a pasta");
    prova.esperar_texto("AlertDialog", "Apagar a pasta Aves?");
    prova.ir_ate("O que fazer com os itens");
    prova.teclar("right");
    prova.acionar_no_dialogo("Apagar a pasta");
    prova.esperar_texto("Status", "Pasta Aves apagada, 3 itens na lixeira.");
    estante
        .acervo
        .biblioteca()
        .trazer_da_lixeira(&estante.itens[..1])
        .expect("o item volta por outro caminho");
    prova.acionar("Desfazer");
    prova.esperar_itens(&["corvo", "gralha", "pega"]);
    assert!(prova.nomes("Alert").is_empty());
    assert_eq!(estante.na_lixeira(), 0);
    assert_eq!(estante.pastas_de(estante.itens[2]), [aves]);
}

#[gpui::test]
fn renomear_e_mudar_a_pasta_de_lugar(cx: &mut TestAppContext) {
    let estante = Estante::com_fotos(&["pega"]);
    let aves = estante.pasta("Aves", None, &[]);
    let referencias = estante.pasta("Referências", None, &[]);
    let mut prova = estante.acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.clicar(MouseButton::Right, PRIMEIRA_PASTA);
    prova.escolher_no_menu("Renomear");
    prova.esperar_texto("Dialog", "Renomear a pasta");
    prova.cx.simulate_input("Pássaros");
    prova.teclar("enter");
    prova.esperar_texto("Button", "Pássaros");
    prova.clicar(MouseButton::Right, PRIMEIRA_PASTA);
    prova.escolher_no_menu("Pôr dentro de");
    prova.escolher_no_menu("Referências");
    prova.esperar_texto("Status", "Pássaros agora fica em Referências.");
    let mae = |estante: &Estante| {
        let leitor = estante
            .acervo
            .biblioteca()
            .leitor()
            .expect("a biblioteca abre");
        let pastas = leitor.pastas().expect("a biblioteca responde");
        pastas
            .into_iter()
            .find(|pasta| pasta.id == aves)
            .and_then(|pasta| pasta.mae)
    };
    assert_eq!(mae(&estante), Some(referencias));
    prova.acionar("Desfazer");
    prova.esperar("a pasta volta", |_| mae(&estante).is_none());
}

#[gpui::test]
fn a_barra_mostra_a_pasta_do_terceiro_nivel(cx: &mut TestAppContext) {
    let estante = Estante::com_fotos(&["pega"]);
    let mae = estante.pasta("Referências", None, &[]);
    let filha = estante.pasta("Pássaros", Some(mae), &[]);
    estante.pasta("Corvídeos", Some(filha), &estante.itens);
    let mut prova = estante.acervo.abrir(cx);
    prova.esperar_itens(&["pega"]);
    prova.esperar_texto("Button", "Corvídeos");
    prova.esperar("a mãe conta as de dentro", |prova| {
        prova.valor("Button", "Referências") == Some("1".into())
    });
    let leitor = estante
        .acervo
        .biblioteca()
        .leitor()
        .expect("a biblioteca abre");
    assert_eq!(leitor.pastas().map(|pastas| pastas.len()).ok(), Some(3));
}
