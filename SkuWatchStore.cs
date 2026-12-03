using System.Text;
using System.Text.Json;
using System.Text.RegularExpressions;

namespace SupraAutoPackLe;

internal sealed record SkuWatchItem(string SKU, DateTime AddedAt, DateTime UpdatedAt, string ProductName = "");

/// <summary>Local, per-Windows-user watch list. No upload and no WMS writes.</summary>
internal sealed class SkuWatchStore
{
    private readonly string _path;
    private readonly object _gate = new();
    private static readonly Regex Format = new("^[A-Z0-9_-]{1,50}$", RegexOptions.Compiled);
    private static readonly JsonSerializerOptions Json = new() { WriteIndented = true };

    public SkuWatchStore(string root) => _path = Path.Combine(root, "sku-watch.json");

    public static string Normalize(string value) => (value ?? "").Trim().ToUpperInvariant();
    public static bool Valid(string value) => Format.IsMatch(Normalize(value));

    public IReadOnlyList<SkuWatchItem> Items()
    {
        lock(_gate)
        {
            if(!File.Exists(_path)) return [];
            var rows = JsonSerializer.Deserialize<List<SkuWatchItem>>(File.ReadAllText(_path, Encoding.UTF8))
                ?? throw new InvalidDataException("Danh sách SKU không hợp lệ.");
            if(rows.Any(x=>!Valid(x.SKU)) ||
               rows.Select(x=>Normalize(x.SKU)).Distinct(StringComparer.Ordinal).Count()!=rows.Count)
                throw new InvalidDataException("Danh sách SKU có mã không hợp lệ hoặc trùng lặp.");
            return rows.OrderBy(x=>x.AddedAt).ToArray();
        }
    }

    public void Add(string value)
    {
        var sku = Normalize(value);
        if(!Valid(sku)) throw new ArgumentException("SKU phải gồm 1–50 ký tự A-Z, 0-9, _ hoặc -.");
        lock(_gate)
        {
            var rows = Items().ToList();
            if(rows.Any(x=>Normalize(x.SKU)==sku))
                throw new InvalidOperationException("SKU đã có trong danh sách.");
            var now=DateTime.Now;
            rows.Add(new SkuWatchItem(sku,now,now));
            Write(rows);
        }
    }

    public void Edit(string original, string replacement)
    {
        var sku=Normalize(replacement);
        if(!Valid(sku)) throw new ArgumentException("SKU phải gồm 1–50 ký tự A-Z, 0-9, _ hoặc -.");
        lock(_gate)
        {
            var rows=Items().ToList();
            var i=rows.FindIndex(x=>Normalize(x.SKU)==Normalize(original));
            if(i<0) throw new InvalidOperationException("Không tìm thấy SKU để sửa.");
            if(rows.Where((_,index)=>index!=i).Any(x=>Normalize(x.SKU)==sku))
                throw new InvalidOperationException("SKU đã có trong danh sách.");
            if(Normalize(rows[i].SKU)==sku)return;
            rows[i]=rows[i] with { SKU=sku, ProductName="", UpdatedAt=DateTime.Now };
            Write(rows);
        }
    }

    public void Delete(string value)
    {
        lock(_gate)
        {
            var rows=Items().ToList();
            if(rows.RemoveAll(x=>Normalize(x.SKU)==Normalize(value))==0)
                throw new InvalidOperationException("SKU không còn trong danh sách.");
            Write(rows);
        }
    }

    // Only update existing watched codes, once per scan, from non-empty WMS names.
    public void LearnNames(IEnumerable<SkuWatchMatch> matches)
    {
        var names=matches.Where(x=>!string.IsNullOrWhiteSpace(x.productName))
            .GroupBy(x=>Normalize(x.sku),StringComparer.Ordinal)
            .Select(g=>new { SKU=g.Key, Names=g.Select(x=>x.productName.Trim())
                .Distinct(StringComparer.Ordinal).ToArray() })
            .Where(x=>x.Names.Length==1)
            .ToDictionary(x=>x.SKU,x=>x.Names[0],StringComparer.Ordinal);
        if(names.Count==0)return;
        lock(_gate)
        {
            var rows=Items().ToList();
            var changed=false;
            var now=DateTime.Now;
            for(int i=0;i<rows.Count;i++)
            {
                var row=rows[i];
                if(names.TryGetValue(Normalize(row.SKU),out var name) &&
                    !string.Equals(row.ProductName,name,StringComparison.Ordinal))
                {
                    rows[i]=row with { ProductName=name,UpdatedAt=now };
                    changed=true;
                }
            }
            if(changed)Write(rows);
        }
    }

    private void Write(List<SkuWatchItem> rows)
    {
        var tmp=_path+".tmp";
        try
        {
            File.WriteAllText(tmp,JsonSerializer.Serialize(rows,Json),new UTF8Encoding(false));
            File.Move(tmp,_path,true);
        }
        finally { try { if(File.Exists(tmp)) File.Delete(tmp); } catch {} }
    }
}
