using System.Diagnostics;
using System.Globalization;

namespace SupraAutoPackLe;

internal sealed class EvenPrintPanel : UserControl
{
    private readonly EvenPrintStore _store;
    private readonly LocalStore _log;
    private readonly DateTimePicker _date=new() {
        Format=DateTimePickerFormat.Custom,CustomFormat="dd/MM/yyyy",Width=140
    };
    private readonly DataGridView _grid=new() {
        Dock=DockStyle.Fill,ReadOnly=true,AllowUserToAddRows=false,
        AllowUserToDeleteRows=false,RowHeadersVisible=false,MultiSelect=false,
        SelectionMode=DataGridViewSelectionMode.FullRowSelect,
        AutoSizeColumnsMode=DataGridViewAutoSizeColumnsMode.Fill,
        BackgroundColor=Color.White,BorderStyle=BorderStyle.None
    };
    private readonly Button _export=new(){Text="XUẤT EXCEL",Width=145,Height=38};
    private readonly Label _error=new(){Dock=DockStyle.Bottom,Height=28,ForeColor=Color.Firebrick,Visible=false};

    public EvenPrintPanel(EvenPrintStore store,LocalStore log)
    {
        _store=store;_log=log;Dock=DockStyle.Fill;
        var root=new TableLayoutPanel{Dock=DockStyle.Fill,Padding=new Padding(20),
            RowCount=3,ColumnCount=1,BackColor=Color.FromArgb(247,249,252)};
        root.RowStyles.Add(new RowStyle(SizeType.Absolute,54));
        root.RowStyles.Add(new RowStyle(SizeType.Absolute,56));
        root.RowStyles.Add(new RowStyle(SizeType.Percent,100));
        root.Controls.Add(new Label{Text="LỊCH SỬ IN TEM",Dock=DockStyle.Fill,
            TextAlign=ContentAlignment.MiddleLeft,Font=new Font("Segoe UI",17,FontStyle.Bold),
            ForeColor=Color.FromArgb(23,48,76)},0,0);
        var toolbar=new FlowLayoutPanel{Dock=DockStyle.Fill,WrapContents=false,
            Padding=new Padding(0,5,0,0),AutoScroll=true};
        var folder=new Button{Text="MỞ THƯ MỤC LƯU TRỮ",Width=235,Height=38};
        toolbar.Controls.Add(new Label{Text="Ngày in",AutoSize=true,Margin=new Padding(0,10,10,0)});
        _date.Margin=new Padding(0,7,20,0);
        toolbar.Controls.Add(_date);toolbar.Controls.Add(folder);toolbar.Controls.Add(_export);
        root.Controls.Add(toolbar,0,1);
        foreach(var h in new[]{"STT","Ngày","Giờ in","SO","Số kiện"})_grid.Columns.Add(h,h);
        float[] weights=[9,20,19,35,17];
        for(int i=0;i<weights.Length;i++)_grid.Columns[i].FillWeight=weights[i];
        var body=new Panel{Dock=DockStyle.Fill};
        body.Controls.Add(_grid);body.Controls.Add(_error);
        root.Controls.Add(body,0,2);
        Controls.Add(root);
        _date.Value=DateTime.Today;
        _date.ValueChanged+=(_,_)=>RefreshList();
        folder.Click+=(_,_)=>OpenFolder();
        _export.Click+=(_,_)=>Export();
        RefreshList();
    }

    public void RefreshList()
    {
        _grid.Rows.Clear();_error.Visible=false;_export.Enabled=false;
        try
        {
            var rows=_store.ForDay(_date.Value.Date);
            int i=0;
            foreach(var row in rows)
                _grid.Rows.Add(++i,row.ConfirmedAt.ToString("dd/MM/yyyy",CultureInfo.InvariantCulture),
                    row.ConfirmedAt.ToString("HH:mm:ss",CultureInfo.InvariantCulture),row.SO,row.Cartons);
            _export.Enabled=true;
        }
        catch(Exception)
        {
            _log.Trace("EVEN","PRINT_RECORD_READ","ERROR");
            _error.Text="Không đọc được lịch sử ngày này. Dữ liệu gốc được giữ nguyên.";
            _error.Visible=true;
        }
    }

    private void OpenFolder()
    {
        try
        {
            Directory.CreateDirectory(_store.DirectoryPath);
            Process.Start(new ProcessStartInfo{FileName=_store.DirectoryPath,UseShellExecute=true});
        }
        catch(Exception)
        {
            MessageBox.Show(this,"Không mở được thư mục lưu trữ.","Lịch sử in tem",
                MessageBoxButtons.OK,MessageBoxIcon.Warning);
        }
    }

    private void Export()
    {
        using var dialog=new SaveFileDialog{Filter="Excel (*.xlsx)|*.xlsx",DefaultExt="xlsx",
            AddExtension=true,OverwritePrompt=true,
            FileName="Lich_su_in_tem_"+_date.Value.ToString("yyyy-MM-dd",CultureInfo.InvariantCulture)+".xlsx"};
        if(dialog.ShowDialog(this)!=DialogResult.OK)return;
        try
        {
            _store.ExportDay(dialog.FileName,_date.Value.Date);
            MessageBox.Show(this,"Đã xuất lịch sử in tem.","Lịch sử in tem",
                MessageBoxButtons.OK,MessageBoxIcon.Information);
        }
        catch(Exception)
        {
            _log.Trace("EVEN","PRINT_RECORD_EXPORT","ERROR");
            MessageBox.Show(this,"Không xuất được lịch sử. Kiểm tra tệp và quyền ghi.","Lịch sử in tem",
                MessageBoxButtons.OK,MessageBoxIcon.Warning);
        }
    }
}
