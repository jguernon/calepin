import SwiftUI
import UIKit
import UniformTypeIdentifiers

/// The note's text (Android's `Editeur` + `Superpositions`): hashtags
/// colored, picture lines pale, confirmed passwords covered by a frosted
/// pill (a tap copies, touch and hold shows it), and a « Copier » pill at the
/// end of every credential line. A UITextView that grows with its text,
/// inside the note's SwiftUI scroll view.
struct EditeurNote: UIViewRepresentable {
    let edition: Edition
    let secretsOui: [String]
    let secretsNon: [String]
    let taille: Int
    var teinte: UIColor?
    var contribution: ((String) -> Void)?
    var revelerCodes = false

    func makeCoordinator() -> Coordinateur { Coordinateur(edition) }

    func makeUIView(context: Context) -> ConteneurEditeur {
        let v = ConteneurEditeur()
        v.teinte = teinte
        context.coordinator.contribution = contribution
        v.texte.delegate = context.coordinator
        v.taille = taille
        v.texte.text = edition.corps
        v.styler()
        v.sujets = edition.sujets()
        v.couper = { [weak c = context.coordinator] sec in c?.edition.couper(sec) }
        context.coordinator.vue = v
        v.pincer = { [weak c = context.coordinator] g in c?.pincer(g) }
        context.coordinator.remplacements = edition.remplacements
        if edition.nouvelle {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.35) { v.texte.becomeFirstResponder() }
        }
        return v
    }

    func updateUIView(_ v: ConteneurEditeur, context: Context) {
        let c = context.coordinator
        c.edition = edition
        c.contribution = contribution
        if v.taille != taille || v.teinte != teinte {
            v.teinte = teinte
            v.taille = taille
            v.styler()
            v.invalidateIntrinsicContentSize()
        }
        // Replaced from outside (task toggle, conversion, picture, sync): the new text, caret kept.
        if c.remplacements != edition.remplacements || (v.texte.text != edition.corps && !v.texte.isFirstResponder) {
            c.remplacements = edition.remplacements
            if v.texte.text != edition.corps {
                let sel = v.texte.selectedRange
                v.texte.text = edition.corps
                v.texte.selectedRange = NSRange(location: min(edition.curseur ?? sel.location, (edition.corps as NSString).length), length: 0)
                v.styler()
                v.invalidateIntrinsicContentSize()
            }
            edition.curseur = nil
            if edition.prendreClavier {
                edition.prendreClavier = false
                DispatchQueue.main.async { v.texte.becomeFirstResponder() }
            }
        }
        v.couper = { [weak c] sec in c?.edition.couper(sec) }
        let sujets = edition.sujets()
        if v.sujets != sujets {
            v.sujets = sujets
            v.setNeedsLayout()
        }
        if v.secretsOui != secretsOui || v.secretsNon != secretsNon || v.revelerCodes != revelerCodes {
            v.secretsOui = secretsOui
            v.secretsNon = secretsNon
            v.revelerCodes = revelerCodes
            v.setNeedsLayout()
        }
    }

    func sizeThatFits(_ proposal: ProposedViewSize, uiView: ConteneurEditeur, context: Context) -> CGSize? {
        let l = proposal.width ?? UIScreen.main.bounds.width - 36
        let h = uiView.texte.sizeThatFits(CGSize(width: l, height: .greatestFiniteMagnitude)).height
        return CGSize(width: l, height: max(320, ceil(h)))
    }

    @MainActor
    final class Coordinateur: NSObject, UITextViewDelegate {
        var edition: Edition
        var contribution: ((String) -> Void)?
        weak var vue: ConteneurEditeur?
        var remplacements = 0

        init(_ e: Edition) { edition = e }

        func textViewDidChange(_ tv: UITextView) {
            guard let v = vue else { return }
            if tv.markedTextRange == nil { v.styler() }
            edition.corps = tv.text
            noterSelection(tv)
            edition.modifie()
            contribution?(tv.text)
            v.sujets = edition.sujets()
            v.invalidateIntrinsicContentSize()
            v.setNeedsLayout()
            suivreCurseur(tv)
        }

        /// Return after "- item" under a task: that line becomes "- [ ] item"
        /// too, then the new line is inserted (one change, the cursor after it).
        func textView(_ tv: UITextView, shouldChangeTextIn range: NSRange, replacementText s: String) -> Bool {
            if edition.partage && (tv.text as NSString).replacingCharacters(in: range, with: s).unicodeScalars.count > 4000 { return false }
            guard s == "\n", range.length == 0, tv.markedTextRange == nil,
                  let (ligne, nouvelle) = Analyse.avantRetour(tv.text, range.location) else { return true }
            let ns = tv.text as NSString
            let suite = ns.substring(from: range.location)
            let remplacement = ns.substring(to: ligne.location) + nouvelle + "\n" + suite
            if edition.partage && remplacement.unicodeScalars.count > 4000 { return true }
            tv.text = remplacement
            let curseur = ligne.location + (nouvelle as NSString).length + 1
            tv.selectedRange = NSRange(location: curseur, length: 0)
            textViewDidChange(tv)
            return false
        }

        func textViewDidChangeSelection(_ tv: UITextView) {
            noterSelection(tv)
            suivreCurseur(tv)
        }

        private func noterSelection(_ tv: UITextView) {
            edition.selection = tv.selectedRange.location
            edition.choisis = tv.selectedRange.length
            edition.compose = tv.markedTextRange != nil
        }

        /// Two fingers: the text's size in this note, whole sizes only.
        private var tailleAvant = TailleTexte.normale
        func pincer(_ g: UIPinchGestureRecognizer) {
            switch g.state {
            case .began: tailleAvant = edition.taille
            case .changed:
                let n = TailleTexte.borner(Int((CGFloat(tailleAvant) * g.scale).rounded()))
                if n != edition.taille {
                    edition.taille = n
                    Depot.shared.annoncer("\(t("Taille du texte")) : \(n)")
                }
            case .ended, .cancelled: if !edition.partage { TailleTexte.shared.garder(edition.id, edition.taille, Depot.shared.m) }
            default: break
            }
        }

        func textViewDidEndEditing(_ tv: UITextView) { edition.enregistrer() }

        /// The caret stays visible above the keyboard: the enclosing scroll view follows it.
        private func suivreCurseur(_ tv: UITextView) {
            guard tv.isFirstResponder, let fin = tv.selectedTextRange?.end else { return }
            DispatchQueue.main.async {
                var s: UIView? = tv.superview
                while let x = s, !(x is UIScrollView) { s = x.superview }
                guard let defile = s as? UIScrollView else { return }
                let r = tv.caretRect(for: fin).insetBy(dx: 0, dy: -24)
                defile.scrollRectToVisible(tv.convert(r, to: defile), animated: false)
            }
        }
    }
}

/// The text view and, above it, the layer of pills (they take touches, the rest goes through).
final class ConteneurEditeur: UIView, UIGestureRecognizerDelegate {
    // TextKit 1: exact positions for every line (TextKit 2 estimates the ones
    // below a wrapped line, and the cut lines and pills landed a line too high).
    let texte = UITextView(usingTextLayoutManager: false)
    private let calque = CalquePassant()
    var secretsOui: [String] = []
    var secretsNon: [String] = []
    /// « Modifier les codes »: no pills over the passwords, no copy pills.
    var revelerCodes = false
    private var pilules: [String: UIView] = [:]
    /// The note's topics: a cut line with scissors before each but the first.
    var sujets: [Analyse.Section]?
    var couper: (Analyse.Section) -> Void = { _ in }
    private var coupes: [LigneCoupe] = []
    /// The text's size, and the height of its lines.
    var teinte: UIColor?
    var taille = TailleTexte.normale
    private var LIGNE: CGFloat { TailleTexte.ligne(taille) }
    var pincer: (UIPinchGestureRecognizer) -> Void = { _ in }
    private var pince: UIPinchGestureRecognizer?

    /// Two fingers anywhere on the note's page: the gesture lives on its scroll view.
    override func didMoveToWindow() {
        super.didMoveToWindow()
        if let p = pince { p.view?.removeGestureRecognizer(p); pince = nil }
        guard window != nil else { return }
        var s: UIView? = superview
        while let x = s, !(x is UIScrollView) { s = x.superview }
        guard let defile = s as? UIScrollView else { return }
        let p = UIPinchGestureRecognizer(target: self, action: #selector(aPince(_:)))
        p.delegate = self
        defile.addGestureRecognizer(p)
        pince = p
    }

    @objc private func aPince(_ g: UIPinchGestureRecognizer) {
        // The page holds still while the fingers change the size.
        if let d = g.view as? UIScrollView { d.panGestureRecognizer.isEnabled = !(g.state == .began || g.state == .changed) }
        pincer(g)
    }

    func gestureRecognizer(_ g: UIGestureRecognizer, shouldRecognizeSimultaneouslyWith autre: UIGestureRecognizer) -> Bool { true }

    override init(frame: CGRect) {
        super.init(frame: frame)
        texte.isScrollEnabled = false
        texte.backgroundColor = .clear
        texte.textContainerInset = .zero
        texte.textContainer.lineFragmentPadding = 0
        texte.font = P.U.police(CGFloat(taille))
        texte.textColor = P.U.texte
        texte.tintColor = P.U.accent
        texte.keyboardAppearance = .dark
        texte.keyboardDismissMode = .interactive
        texte.dataDetectorTypes = []
        texte.typingAttributes = base
        addSubview(texte)
        addSubview(calque)
        let indication = UILabel()
        indication.tag = 77
        indication.text = t("Écris… #hashtag pour classer, - pour une liste")
        indication.font = P.U.police(CGFloat(taille))
        indication.textColor = P.U.textePale
        indication.numberOfLines = 0
        insertSubview(indication, belowSubview: texte)
    }

    required init?(coder: NSCoder) { fatalError() }

    private var base: [NSAttributedString.Key: Any] {
        let p = NSMutableParagraphStyle()
        p.minimumLineHeight = LIGNE
        p.maximumLineHeight = LIGNE
        let police = P.U.police(CGFloat(taille))
        return [.font: police, .foregroundColor: teinte ?? P.U.texte, .paragraphStyle: p, .baselineOffset: (LIGNE - police.lineHeight) / 4]
    }

    /// Hashtags in the tag color, picture lines pale (the desktop's text decorations).
    func styler() {
        let s = texte.textStorage
        let tout = NSRange(location: 0, length: s.length)
        let sel = texte.selectedRange
        s.beginEditing()
        s.setAttributes(base, range: tout)
        let corps = texte.text ?? ""
        for tg in Analyse.tags(corps) where tg.fin <= s.length {
            s.addAttributes([.foregroundColor: P.U.tag, .font: P.U.police(CGFloat(taille), weight: .medium)],
                            range: NSRange(location: tg.debut, length: tg.fin - tg.debut))
        }
        var debut = 0
        for l in Analyse.decoupeInclusive(corps) {
            let n = l.longueur
            if Analyse.idImage(l) != nil {
                let lg = l.hasSuffix("\n") ? n - 1 : n
                s.addAttributes([.foregroundColor: P.U.textePale.withAlphaComponent(0.6), .font: P.U.police(12)],
                                range: NSRange(location: debut, length: lg))
            }
            if Totaux.estTotal(l) {
                s.addAttributes([.foregroundColor: P.U.accent, .font: P.U.police(CGFloat(taille), weight: .bold)],
                                range: NSRange(location: debut, length: l.hasSuffix("\n") ? n - 1 : n))
            }
            debut += n
        }
        s.endEditing()
        texte.selectedRange = sel
        texte.typingAttributes = base
        (viewWithTag(77) as? UILabel)?.font = P.U.police(CGFloat(taille))
        viewWithTag(77)?.isHidden = !corps.isEmpty
        setNeedsLayout()
    }

    override var intrinsicContentSize: CGSize {
        CGSize(width: UIView.noIntrinsicMetric, height: texte.sizeThatFits(CGSize(width: bounds.width, height: .greatestFiniteMagnitude)).height)
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        texte.frame = bounds
        calque.frame = bounds
        if let l = viewWithTag(77) {
            l.frame = CGRect(x: 0, y: 0, width: bounds.width, height: l.sizeThatFits(CGSize(width: bounds.width, height: 200)).height)
        }
        placerPilules()
        placerCoupes()
        // Once more after this pass: wrapping may still change with the final width.
        DispatchQueue.main.async { [weak self] in self?.placerCoupes() }
    }

    /// The cut lines (the desktop's dashed line and scissors), between topics.
    private func placerCoupes() {
        // The text must be laid out at its real width first (wrapped lines).
        texte.layoutIfNeeded()
        texte.layoutManager.ensureLayout(for: texte.textContainer)
        let corps = texte.text ?? ""
        let ls = Analyse.lignes(corps)
        var debuts = [0]
        for (i, c) in corps.utf16.enumerated() where c == 10 { debuts.append(i + 1) }
        let secs = Array((sujets ?? []).dropFirst())
        while coupes.count > secs.count { coupes.removeLast().removeFromSuperview() }
        while coupes.count < secs.count {
            let l = LigneCoupe()
            calque.addSubview(l)
            coupes.append(l)
        }
        for (k, s) in secs.enumerated() {
            let l = s.lignes.lowerBound
            let n = (corps as NSString).length
            guard l < debuts.count, debuts[l] < n, let r = rectangles(debuts[l], debuts[l] + 1).first else {
                coupes[k].isHidden = true
                continue
            }
            let haut = r.minY
            let prevVide = l > 0 && ls[l - 1].estBlanc
            let y = prevVide ? haut - LIGNE / 2 : haut
            coupes[k].isHidden = false
            coupes[k].frame = CGRect(x: 0, y: y - 14, width: bounds.width, height: 28)
            coupes[k].action = { [weak self] in self?.couper(s) }
        }
    }

    /// The password pills and copy pills (Android's `Superpositions`).
    private func placerPilules() {
        let corps = texte.text ?? ""
        let n = (corps as NSString).length
        var gardees = Set<String>()
        var lignesCopie = Set<Int>()
        // Where a cut password's copy pill goes (right after it), by visual line top.
        var apresPilule: [CGFloat: CGFloat] = [:]
        let largeurCopie = PiluleCopier.largeurType
        let debuts: [Int] = {
            var d = [0]
            for (i, c) in corps.utf16.enumerated() where c == 10 { d.append(i + 1) }
            return d
        }()
        for (k, c) in (revelerCodes ? [] : Secrets.detecter(corps)).enumerated() {
            let e = Secrets.empreinte(c.valeur)
            let confirme = secretsOui.contains(e)
            if c.genre == .motDePasse && !confirme { continue }
            if c.genre != .motDePasse && secretsNon.contains(e) { continue }
            if c.fin > n { continue }
            if c.genre == .motDePasse {
                let rs = rectangles(c.debut, c.fin)
                for (j, r) in rs.enumerated() {
                    let cle = "s\(k)-\(j)-\(c.valeur.hashValue)"
                    gardees.insert(cle)
                    let p = (pilules[cle] as? PiluleSecrete) ?? {
                        let x = PiluleSecrete(valeur: c.valeur)
                        self.calque.insertSubview(x, at: self.calque.subviews.count)
                        self.pilules[cle] = x
                        return x
                    }()
                    let gauche = r.minX - 2
                    var w = r.width + 6
                    // The last piece stops short so its copy pill fits beside it, on screen.
                    var coupe = false
                    if j == rs.count - 1 {
                        let max = bounds.width - largeurCopie - 8 - gauche
                        if w > max {
                            w = Swift.max(24, max)
                            coupe = true
                            apresPilule[r.minY] = gauche + w + 8
                        }
                    }
                    p.frame = CGRect(x: gauche, y: r.minY + 1, width: w, height: LIGNE - 2)
                    // Under the pill, the page's own color: no letter at its rounded ends,
                    // nor (cut short) past it up to the edge.
                    let cleF = "f" + cle
                    gardees.insert(cleF)
                    let f = pilules[cleF] ?? {
                        let x = UIView()
                        x.isUserInteractionEnabled = false
                        self.pilules[cleF] = x
                        return x
                    }()
                    f.backgroundColor = P.U.fil
                    if f.superview == nil { calque.insertSubview(f, belowSubview: p) }
                    f.frame = CGRect(x: gauche, y: r.minY, width: coupe ? bounds.width - gauche : w, height: LIGNE)
                }
            }
            // One copy pill per line, after its text.
            guard let li = debuts.lastIndex(where: { $0 <= c.debut }), lignesCopie.insert(li).inserted else { continue }
            let finLigne = li + 1 < debuts.count ? debuts[li + 1] - 1 : n
            guard let pos = texte.position(from: texte.beginningOfDocument, offset: finLigne) else { continue }
            let caret = texte.caretRect(for: pos)
            let quoi: String
            switch c.genre {
            case .motDePasse: quoi = t("Mot de passe")
            case .courriel: quoi = t("Courriel")
            case .utilisateur: quoi = t("Utilisateur")
            }
            let cle = "c\(li)-\(c.valeur.hashValue)"
            gardees.insert(cle)
            let p = (pilules[cle] as? PiluleCopier) ?? {
                let x = PiluleCopier()
                self.calque.addSubview(x)
                self.pilules[cle] = x
                return x
            }()
            p.configurer(valeur: c.valeur, quoi: quoi, secret: c.genre == .motDePasse)
            let l = p.largeur
            let ligneHaut = floor(caret.midY / LIGNE) * LIGNE
            let x = apresPilule[ligneHaut] ?? max(0, min(caret.maxX + 12, bounds.width - l))
            p.frame = CGRect(x: x, y: ligneHaut + 1, width: l, height: LIGNE - 2)
            calque.bringSubviewToFront(p)
        }
        for (cle, v) in pilules where !gardees.contains(cle) {
            v.removeFromSuperview()
            pilules[cle] = nil
        }
    }

    /// One rectangle per visual line of a range.
    private func rectangles(_ debut: Int, _ fin: Int) -> [CGRect] {
        guard let a = texte.position(from: texte.beginningOfDocument, offset: debut),
              let b = texte.position(from: texte.beginningOfDocument, offset: fin),
              let r = texte.textRange(from: a, to: b) else { return [] }
        return texte.selectionRects(for: r).map(\.rect).filter { $0.width > 0.5 && $0.height > 0.5 }
            .map { CGRect(x: $0.minX, y: floor($0.midY / LIGNE) * LIGNE, width: $0.width, height: LIGNE) }
    }
}

/// A dashed line with scissors at its left end: a tap cuts that topic off.
final class LigneCoupe: UIView {
    var action: () -> Void = {}
    private let bouton = UIButton(type: .system)
    private let trait = CAShapeLayer()

    override init(frame: CGRect) {
        super.init(frame: frame)
        bouton.setImage(UIImage(systemName: "scissors", withConfiguration: UIImage.SymbolConfiguration(pointSize: 14, weight: .medium)), for: .normal)
        bouton.tintColor = P.U.tag
        bouton.accessibilityLabel = t("Couper ici")
        bouton.addTarget(self, action: #selector(toucher), for: .touchUpInside)
        addSubview(bouton)
        trait.strokeColor = P.U.tag.cgColor
        trait.lineWidth = 1.5
        trait.lineDashPattern = [7, 5]
        trait.fillColor = nil
        layer.addSublayer(trait)
    }

    required init?(coder: NSCoder) { fatalError() }

    override func layoutSubviews() {
        super.layoutSubviews()
        bouton.frame = CGRect(x: 0, y: 0, width: 28, height: bounds.height)
        let p = UIBezierPath()
        p.move(to: CGPoint(x: 30, y: bounds.midY))
        p.addLine(to: CGPoint(x: bounds.width, y: bounds.midY))
        trait.path = p.cgPath
    }

    // Only the scissors take touches: the text under the line stays editable.
    override func point(inside point: CGPoint, with event: UIEvent?) -> Bool { bouton.frame.contains(point) }

    @objc private func toucher() { action() }
}

/// Lets touches through, except on its pills.
final class CalquePassant: UIView {
    override func hitTest(_ point: CGPoint, with event: UIEvent?) -> UIView? {
        let v = super.hitTest(point, with: event)
        return v === self ? nil : v
    }
}

@MainActor
func copier(_ valeur: String, _ quoi: String, secret: Bool) {
    if secret {
        // A password: local only (no Handoff) and gone after two minutes.
        UIPasteboard.general.setItems([[UTType.plainText.identifier: valeur]],
                                      options: [.localOnly: true, .expirationDate: Date().addingTimeInterval(120)])
    } else {
        UIPasteboard.general.string = valeur
    }
    UIImpactFeedbackGenerator(style: .light).impactOccurred()
    Depot.shared.annoncer(fe("\(quoi) copié", "\(quoi) copied"))
}

/// A hidden password: soft smears drifting slowly under a frosted pill, so
/// they only show softened through the frost (the desktop's `blur()`).
/// Touch and hold shows the password; a tap copies it.
final class PiluleSecrete: UIView {
    let valeur: String
    private let flou = UIVisualEffectView(effect: UIBlurEffect(style: P.clair ? .systemUltraThinMaterialLight : .systemUltraThinMaterialDark))
    private let fond = UIView()
    private var taches: [CAGradientLayer] = []

    init(valeur: String) {
        self.valeur = valeur
        super.init(frame: .zero)
        clipsToBounds = true
        fond.backgroundColor = P.U.champ
        addSubview(fond)
        addSubview(flou)
        flou.contentView.backgroundColor = P.U.champ.withAlphaComponent(0.35)
        layer.borderWidth = 0.6
        layer.borderColor = UIColor.white.withAlphaComponent(0.10).cgColor
        isAccessibilityElement = true
        accessibilityLabel = t("Mot de passe")
        accessibilityHint = t("Toucher : copier · garder le doigt : voir")
        addGestureRecognizer(UITapGestureRecognizer(target: self, action: #selector(toucher)))
        let appui = UILongPressGestureRecognizer(target: self, action: #selector(appuyer(_:)))
        appui.minimumPressDuration = 0.35
        addGestureRecognizer(appui)
    }

    required init?(coder: NSCoder) { fatalError() }

    override func layoutSubviews() {
        super.layoutSubviews()
        layer.cornerRadius = bounds.height / 2
        fond.frame = bounds
        flou.frame = bounds
        let marge: CGFloat = 8
        let n = max(2, Int(ceil((bounds.width - 2 * marge) / 20)))
        if taches.count != n {
            taches.forEach { $0.removeFromSuperlayer() }
            taches = (0..<n).map { i in
                let g = CAGradientLayer()
                g.type = .radial
                let gris = UIColor(white: 0.85, alpha: 1)
                g.colors = [gris.withAlphaComponent(0.75).cgColor, gris.withAlphaComponent(0.34).cgColor, gris.withAlphaComponent(0).cgColor]
                g.locations = [0, 0.55, 1]
                g.startPoint = CGPoint(x: 0.5, y: 0.5)
                g.endPoint = CGPoint(x: 1, y: 1)
                fond.layer.addSublayer(g)
                // The slow drift (4 s, as on Android), each smear out of phase.
                let a = CABasicAnimation(keyPath: "position.x")
                a.byValue = 5
                a.duration = 2
                a.autoreverses = true
                a.repeatCount = .infinity
                a.timeOffset = Double(i) * 0.67
                a.timingFunction = CAMediaTimingFunction(name: .easeInEaseOut)
                g.add(a, forKey: "derive")
                let o = CABasicAnimation(keyPath: "opacity")
                o.fromValue = 0.8
                o.toValue = 1
                o.duration = 2
                o.autoreverses = true
                o.repeatCount = .infinity
                o.timeOffset = Double(i) * 1.1
                g.add(o, forKey: "souffle")
                return g
            }
        }
        let pas = (bounds.width - 2 * marge) / CGFloat(n)
        let lw = max(pas * 0.9, 10), lh: CGFloat = 10
        for (i, g) in taches.enumerated() {
            let cx = marge + CGFloat(i) * pas + pas / 2 - 2.5
            g.frame = CGRect(x: cx - lw / 2, y: bounds.midY - lh / 2, width: lw, height: lh)
        }
    }

    @objc private func toucher() { copier(valeur, t("Mot de passe"), secret: true) }

    @objc private func appuyer(_ g: UILongPressGestureRecognizer) {
        switch g.state {
        case .began:
            UIImpactFeedbackGenerator(style: .soft).impactOccurred()
            fond.isHidden = true
            flou.isHidden = true
            layer.borderWidth = 0
        case .ended, .cancelled, .failed:
            fond.isHidden = false
            flou.isHidden = false
            layer.borderWidth = 0.6
        default: break
        }
    }
}

/// The « Copier » pill at the end of a credential line, the hidden password's height.
final class PiluleCopier: UIView {
    private let icone = UIImageView(image: UIImage(systemName: Icone.copier, withConfiguration: UIImage.SymbolConfiguration(pointSize: 11)))
    private let etiquette = UILabel()
    private var valeur = ""
    private var quoi = ""
    private var secret = false

    override init(frame: CGRect) {
        super.init(frame: frame)
        backgroundColor = P.U.surface
        icone.tintColor = P.U.icone
        etiquette.text = t("Copier")
        etiquette.font = P.U.police(12)
        etiquette.textColor = P.U.texte
        addSubview(icone)
        addSubview(etiquette)
        isAccessibilityElement = true
        accessibilityTraits = .button
        addGestureRecognizer(UITapGestureRecognizer(target: self, action: #selector(toucher)))
    }

    required init?(coder: NSCoder) { fatalError() }

    func configurer(valeur: String, quoi: String, secret: Bool) {
        self.valeur = valeur
        self.quoi = quoi
        self.secret = secret
        accessibilityLabel = "\(t("Copier")) · \(quoi)"
        etiquette.text = t("Copier")
    }

    var largeur: CGFloat { 11 + 13 + 5 + etiquette.sizeThatFits(.zero).width + 11 }
    /// The same width before any pill exists (a cut password leaves it this room).
    static var largeurType: CGFloat {
        let l = UILabel()
        l.text = t("Copier")
        l.font = P.U.police(12)
        return 11 + 13 + 5 + l.sizeThatFits(.zero).width + 11
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        layer.cornerRadius = bounds.height / 2
        icone.frame = CGRect(x: 11, y: (bounds.height - 13) / 2, width: 13, height: 13)
        icone.contentMode = .scaleAspectFit
        let w = etiquette.sizeThatFits(.zero).width
        etiquette.frame = CGRect(x: 29, y: 0, width: w, height: bounds.height)
    }

    @objc private func toucher() { copier(valeur, quoi, secret: secret) }
}
