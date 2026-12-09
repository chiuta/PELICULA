import Foundation
import AVFoundation
import UIKit

struct Recording: Identifiable, Hashable {
    let url: URL
    var id: URL { url }
    var name: String { url.lastPathComponent }
    let size: Int64
    let date: Date
}

enum Store {
    static let group = "group.tf.trom.pelicula"

    static var directory: URL {
        let base = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: group)
            ?? FileManager.default.urls(for: .documentDirectory, in: .userDomainMask)[0]
        let d = base.appendingPathComponent("Recordings", isDirectory: true)
        try? FileManager.default.createDirectory(at: d, withIntermediateDirectories: true)
        return d
    }

    static func list() -> [Recording] {
        let keys: [URLResourceKey] = [.fileSizeKey, .contentModificationDateKey]
        let files = (try? FileManager.default.contentsOfDirectory(at: directory, includingPropertiesForKeys: keys)) ?? []
        return files.filter { $0.pathExtension.lowercased() == "mp4" }.compactMap { u in
            let v = try? u.resourceValues(forKeys: Set(keys))
            return Recording(url: u, size: Int64(v?.fileSize ?? 0), date: v?.contentModificationDate ?? .distantPast)
        }.sorted { $0.date > $1.date }
    }

    static func delete(_ r: Recording) { try? FileManager.default.removeItem(at: r.url) }

    static func thumbnail(_ r: Recording) -> UIImage? {
        let g = AVAssetImageGenerator(asset: AVAsset(url: r.url))
        g.appliesPreferredTrackTransform = true
        g.maximumSize = CGSize(width: 480, height: 480)
        guard let cg = try? g.copyCGImage(at: .zero, actualTime: nil) else { return nil }
        return UIImage(cgImage: cg)
    }

    static func saveToPhotos(_ r: Recording) {
        UISaveVideoAtPathToSavedPhotosAlbum(r.url.path, nil, nil, nil)
    }
}
