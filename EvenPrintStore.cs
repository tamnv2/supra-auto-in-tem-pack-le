using System.Globalization;
using System.Text;
using System.Text.Json;
using ClosedXML.Excel;

namespace SupraAutoPackLe;

internal sealed record EvenPrintEntry(DateTime ConfirmedAt,string SO,int Cartons);

/// <summary>Local business records only. Separate from loose packing and technical logs.</summary>
internal sealed class EvenPrintStore(string root)
{
    private static readonly object Gate=new();
    public string DirectoryPath => Path.Combine(root,"PrintHistory");
    private string DayPath(DateTime day) => Path.Combine(DirectoryPath,
        day.ToString("yyyy-MM-dd",CultureInfo.InvariantCulture)+".jsonl");

    public void Append(EvenPrintEntry entry)
    {
        if(entry.ConfirmedAt==default || entry.Cartons<1 ||
           !System.Text.RegularExpressions.Regex.IsMatch(entry.SO,@"^[A-Z0-9_-]{5,50}$"))
            throw new ArgumentException("Thông tin lượt in không hợp lệ.");
        lock(Gate)
        {
            Directory.CreateDirectory(DirectoryPath);
            using var stream=new FileStream(DayPath(entry.ConfirmedAt),FileMode.Append,
                FileAccess.Write,FileShare.Read);
            var bytes=Encoding.UTF8.GetBytes(JsonSerializer.Serialize(entry)+"\n");
            stream.Write(bytes);
            stream.Flush(true);
        }
    }

    public IReadOnlyList<EvenPrintEntry> ForDay(DateTime day)
    {
        lock(Gate)
        {
            var path=DayPath(day);
            if(!File.Exists(path))return [];
            var rows=new List<EvenPrintEntry>();
            foreach(var line in File.ReadLines(path,Encoding.UTF8))
            {
                if(string.IsNullOrWhiteSpace(line))continue;
                var row=JsonSerializer.Deserialize<EvenPrintEntry>(line);
                if(row is null || row.ConfirmedAt.Date!=day.Date || row.Cartons<1 ||
                    !System.Text.RegularExpressions.Regex.IsMatch(row.SO??"", @"^[A-Z0-9_-]{5,50}$"))
                    throw new InvalidDataException("Lịch sử in tem không hợp lệ.");
                rows.Add(row);
            }
            return rows.OrderBy(x=>x.ConfirmedAt).ToArray();
        }
    }

    public void ExportDay(string filename,DateTime day)
    {
        var rows=ForDay(day);
        using var book=new XLWorkbook();
        var ws=book.Worksheets.Add("Lịch sử in tem");
        string[] headers=["STT","Ngày","Giờ in","SO","Số kiện"];
        for(int i=0;i<headers.Length;i++)ws.Cell(1,i+1).Value=headers[i];
        for(int i=0;i<rows.Count;i++)
        {
            var row=rows[i];
            int r=i+2;
            ws.Cell(r,1).Value=i+1;
            ws.Cell(r,2).Value=row.ConfirmedAt.Date;
            ws.Cell(r,3).Value=row.ConfirmedAt.TimeOfDay;
            ws.Cell(r,4).Value=row.SO;
            ws.Cell(r,5).Value=row.Cartons;
        }
        ws.Column(2).Style.DateFormat.Format="dd/mm/yyyy";
        ws.Column(3).Style.DateFormat.Format="hh:mm:ss";
        var header=ws.Range(1,1,1,5);
        header.Style.Font.Bold=true;
        header.Style.Fill.BackgroundColor=XLColor.FromHtml("#17304C");
        header.Style.Font.FontColor=XLColor.White;
        ws.Column(1).Width=8;ws.Column(2).Width=16;
        ws.Column(3).Width=14;ws.Column(4).Width=30;ws.Column(5).Width=12;
        ws.SheetView.FreezeRows(1);
        ws.Range(1,1,rows.Count+1,5).SetAutoFilter();
        book.SaveAs(filename);
    }
}
