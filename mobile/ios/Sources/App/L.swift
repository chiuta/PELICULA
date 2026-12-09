import Foundation
import SwiftUI

/// Traduceri: limba aleasă în aplicație (sau cea a sistemului) → fișierul <cod>.lproj/Localizable.strings.
enum L {
    static let rtl: Set<String> = ["yi"]

    static var code: String {
        let c = UserDefaults.standard.string(forKey: "lang") ?? ""
        if !c.isEmpty { return c }
        let pref = Locale.preferredLanguages.first ?? "en"
        return String(pref.split(separator: "-").first ?? "en")
    }

    static func s(_ key: String) -> String {
        for c in [code, "en"] {
            if let p = Bundle.main.path(forResource: c, ofType: "lproj"), let b = Bundle(path: p) {
                let v = b.localizedString(forKey: key, value: nil, table: nil)
                if v != key { return v }
            }
        }
        return key
    }

    static var direction: LayoutDirection { rtl.contains(code) ? .rightToLeft : .leftToRight }

    /// (cod, nume) din languages.tsv
    static var languages: [(String, String)] {
        guard let p = Bundle.main.path(forResource: "languages", ofType: "tsv"),
              let t = try? String(contentsOfFile: p, encoding: .utf8) else { return [] }
        return t.split(separator: "\n").compactMap { line in
            let f = line.split(separator: "\t", maxSplits: 1).map(String.init)
            return f.count == 2 ? (f[0], f[1]) : nil
        }
    }
}
