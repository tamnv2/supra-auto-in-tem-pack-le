using ClosedXML.Excel;
using System.IO.Compression;
using System.Globalization;

namespace SupraAutoPackLe;

internal static class StartupSmoke
{
    public static int Run()
    {
        var tmp=Path.Combine(Path.GetTempPath(),"supra-pack-selftest-"+Guid.NewGuid().ToString("N"));
        try
        {
            var store=new LocalStore(tmp);
            var gather=new GatherAccountStore(tmp);
            if(gather.Load() is not null)throw new Exception("GATHER_INITIAL_NOT_EMPTY");
            var testAccount=new GatherAccount("sample-account","sample-password-unique-test");
            gather.Save(testAccount);
            if(new GatherAccountStore(tmp).Load()!=testAccount)throw new Exception("GATHER_ROUNDTRIP_FAILED");
            var encrypted=File.ReadAllBytes(Path.Combine(tmp,"gather-account.dpapi"));
            if(System.Text.Encoding.UTF8.GetString(encrypted).Contains(testAccount.Password,StringComparison.Ordinal))
                throw new Exception("GATHER_PLAINTEXT");
            gather.Clear();
            if(gather.Load() is not null)throw new Exception("GATHER_CLEAR_FAILED");
            var hy1=new GatherAccountStore(tmp,"HY1");
            var hy2=new GatherAccountStore(tmp,"HY2");
            var firstAccount=new GatherAccount("test-first","first-test-password");
            var secondAccount=new GatherAccount("test-second","second-test-password");
            hy1.Save(firstAccount);
            hy2.Save(secondAccount);
            if(new GatherAccountStore(tmp,"HY1").Load()!=firstAccount ||
               new GatherAccountStore(tmp,"HY2").Load()!=secondAccount)
                throw new Exception("GATHER_SLOT_ISOLATION_FAILED");
            hy1.Clear();
            if(hy1.Load()!=null || hy2.Load()!=secondAccount)
                throw new Exception("GATHER_SLOT_CLEAR_FAILED");
            hy2.Clear();
            var schema=new GatherProfile("https://example.invalid/",[],new(),new()
                {{"data","data"},{"status","status"},{"error","error"},{"messages","messages"}},new(),"",[]);
            using(var valid=System.Text.Json.JsonDocument.Parse("{\"status\":true,\"data\":null}"))
                GatherClient.RequireSuccess(schema,valid.RootElement);
            foreach(var bad in new[]{"{}","{\"status\":false}","{\"status\":true,\"data\":{\"status\":false}}","{\"status\":true,\"error\":\"test\"}"})
            {
                using var doc=System.Text.Json.JsonDocument.Parse(bad);
                bool rejected=false;
                try{GatherClient.RequireSuccess(schema,doc.RootElement);}catch(GatherFailure){rejected=true;}
                if(!rejected)throw new Exception("GATHER_FALSE_SUCCESS");
            }
            if(GatherClient.IsActivated(tmp))throw new Exception("GATHER_ACTIVATION_INITIAL");
            if(GatherClient.Activate(tmp,"wrong-password"))throw new Exception("GATHER_ACTIVATION_INVALID");
            GatherMockSmoke.Run(tmp).GetAwaiter().GetResult();
            store.SavePeople(["Người thử A","Người thử B","Người thử A"]);
            if(store.LoadPeople().Count!=2)throw new Exception("PEOPLE_DEDUP_FAILED");
            store.AppendHistory(new HistoryRow("15/10/2026","08:00:00","08:00:09",9,
                "Người thử A","SO12345678","DO12345678","UI_WORKFLOW_COMPLETE"));
            store.AppendHistory(new HistoryRow("14/10/2026","08:01:00","08:01:05",5,
                "Người thử B","SO12345679","DO12345679","UNCERTAIN_CHECK_WMS"));
            store.AppendHistory(new HistoryRow("15/10/2026","08:03:00","08:03:02",2,
                "Người thử B","","","OPERATOR_CANCELLED"));
            if(store.FilterHistory(new DateTime(2026,10,15),new DateTime(2026,10,15)).Count!=2)
                throw new Exception("TODAY_FILTER_FAILED");
            if(store.FilterHistory(new DateTime(2026,10,14),new DateTime(2026,10,14)).Count!=1)
                throw new Exception("PREVIOUS_DAY_FILTER_FAILED");
            if(store.FilterHistory(resultFilter:"INCOMPLETE").Count!=2)
                throw new Exception("INCOMPLETE_FILTER_FAILED");
            if(LocalStore.ResultLabel("UNCERTAIN_CHECK_WMS")!="Chưa hoàn tất - cần kiểm tra WMS")
                throw new Exception("VI_RESULT_FAILED");
            var file=Path.Combine(tmp,"test.xlsx");
            store.ExportHistoryXlsx(file);
            using(var book=new XLWorkbook(file))
            {
                var sheet=book.Worksheet("Lịch sử in tem");
                if(sheet.Cell(2,5).GetString()!="Người thử A" ||
                   sheet.Cell(2,6).GetString()!="SO12345678" ||
                   sheet.Cell(2,7).GetString()!="DO12345678")
                    throw new Exception("XLSX_VALUES_FAILED");
            }
            // Durable correction report is distinct from the loose-packing history.
            var correctionId=Guid.NewGuid().ToString("N");
            var firstCorrection=new CartonCorrectionRow(correctionId,"SO12345678",
                new DateTime(2026,11,2,17,52,20),"31",30,"Kiểm đếm thực tế thiếu một kiện");
            if(!store.TryAppendCartonCorrection(firstCorrection))
                throw new Exception("CARTON_CORRECTION_WRITE_FAILED");
            var nextCorrection=new CartonCorrectionRow(Guid.NewGuid().ToString("N"),
                "SO12345678",new DateTime(2026,11,3,8,3,5),"30",29,"=1+1");
            if(!store.TryAppendCartonCorrection(nextCorrection))
                throw new Exception("CARTON_CORRECTION_SECOND_WRITE_FAILED");
            var rebootedCorrections=new LocalStore(tmp).CartonCorrections();
            if(rebootedCorrections.Count!=2 ||
               rebootedCorrections[0].SO!="SO12345678" ||
               rebootedCorrections[0].Reason!="Kiểm đếm thực tế thiếu một kiện")
                throw new Exception("CARTON_CORRECTION_RESTART_FAILED");
            if(store.FilterCartonCorrections(new DateTime(2026,11,2),
                new DateTime(2026,11,2)).Count!=1)
                throw new Exception("CARTON_CORRECTION_DATE_FILTER_FAILED");
            var cartonFile=Path.Combine(tmp,"carton-report.xlsx");
            store.ExportCartonCorrectionsXlsx(cartonFile);
            using(var book=new XLWorkbook(cartonFile))
            {
                var ws=book.Worksheet("Báo cáo sửa kiện");
                if(ws.LastRowUsed()?.RowNumber()!=3)
                    throw new Exception("CARTON_XLSX_ROWS");
                if(ws.Cell(1,1).GetString()!="Mã SO" ||
                   ws.Cell(1,5).GetString()!="Lý do sửa")
                    throw new Exception("CARTON_XLSX_HEADER");
                if(ws.Cell(2,1).GetString()!="SO12345678")
                    throw new Exception("CARTON_XLSX_SO");
                if(ws.Cell(2,3).GetDouble()!=31 ||
                   ws.Cell(2,4).GetDouble()!=30)
                    throw new Exception("CARTON_XLSX_QUANTITY");
                if(ws.Cell(2,5).GetString()!="Kiểm đếm thực tế thiếu một kiện")
                    throw new Exception("CARTON_XLSX_REASON");
                if(ws.Cell(2,2).GetDateTime()!=new DateTime(2026,11,2,17,52,20))
                    throw new Exception("CARTON_XLSX_TIMESTAMP");
                if(ws.Cell(3,5).HasFormula)
                    throw new Exception("CARTON_XLSX_FORMULA");
            }
            var skuStore=new SkuWatchStore(tmp);
            File.WriteAllText(Path.Combine(tmp,"sku-watch.json"),
                """[{"SKU":"TEST123","AddedAt":"2026-12-03T07:00:00","UpdatedAt":"2026-12-03T07:00:00"}]""");
            if(!string.IsNullOrEmpty(skuStore.Items().Single().ProductName))
                throw new Exception("SKU_LEGACY_NAME");
            skuStore.LearnNames([new SkuWatchMatch{sku="TEST123",productName="Sản phẩm thử"}]);
            var learned=new SkuWatchStore(tmp).Items().Single();
            if(learned.ProductName!="Sản phẩm thử" || learned.AddedAt!=new DateTime(2026,12,3,7,0,0))
                throw new Exception("SKU_NAME_PERSIST");
            skuStore.LearnNames([new SkuWatchMatch{sku="TEST123",productName="Sản phẩm thử"}]);
            if(skuStore.Items().Single().UpdatedAt!=learned.UpdatedAt)
                throw new Exception("SKU_NAME_NOOP");
            skuStore.Edit("TEST123","TEST124");
            if(!string.IsNullOrEmpty(skuStore.Items().Single().ProductName))
                throw new Exception("SKU_EDIT_NAME_RESET");
            var evenStore=new EvenPrintStore(tmp);
            var printAt=new DateTime(2026,12,3,8,41,15);
            evenStore.Append(new EvenPrintEntry(printAt,"SO12345678",5));
            evenStore.Append(new EvenPrintEntry(printAt.AddSeconds(2),"SO12345678",7));
            evenStore.Append(new EvenPrintEntry(printAt.AddDays(1),"SO12345679",3));
            var prints=new EvenPrintStore(tmp).ForDay(printAt);
            if(prints.Count!=2 || prints[0].ConfirmedAt!=printAt || prints[1].Cartons!=7 ||
                !File.Exists(Path.Combine(evenStore.DirectoryPath,"2026-12-03.jsonl")))
                throw new Exception("EVEN_PRINT_DAY_PERSIST");
            var evenFile=Path.Combine(tmp,"even-print.xlsx");
            evenStore.ExportDay(evenFile,printAt);
            using(var book=new XLWorkbook(evenFile))
            {
                var ws=book.Worksheet("Lịch sử in tem");
                if(ws.LastRowUsed()?.RowNumber()!=3 || ws.Cell(2,2).GetDateTime()!=printAt.Date ||
                    ws.Cell(2,3).GetTimeSpan()!=printAt.TimeOfDay || ws.Cell(2,4).GetString()!="SO12345678" ||
                    ws.Cell(3,5).GetDouble()!=7)
                    throw new Exception("EVEN_PRINT_XLSX");
            }
            var checkpointId=Guid.NewGuid().ToString("N");
            var checkpoint=new HistoryRow("15/10/2026","09:00:00","09:00:03",3,
                "Người thử A","","","IN_PROGRESS"){AttemptId=checkpointId,Phase="START"};
            if(!store.TryAppendHistory(checkpoint,"START"))throw new Exception("SAVE_CHECKPOINT_FAILED");
            if(!store.TryAppendHistory(checkpoint with {Phase="FINAL",Result="UNCERTAIN_CHECK_WMS"},"FINAL"))
                throw new Exception("SAVE_FINAL_FAILED");
            var afterRestart=new LocalStore(tmp).History().Where(r=>r.AttemptId==checkpointId).ToList();
            if(afterRestart.Count!=1||afterRestart[0].Result!="UNCERTAIN_CHECK_WMS")
                throw new Exception("CHECKPOINT_DEDUP_RESTART_FAILED");
            var filtered=Path.Combine(tmp,"filtered.xlsx");
            store.ExportHistoryXlsx(filtered,new DateTime(2026,10,15),new DateTime(2026,10,15),"COMPLETED");
            using(var book=new XLWorkbook(filtered))
            {
                var sheet=book.Worksheet("Lịch sử in tem");
                if(sheet.LastRowUsed()?.RowNumber()!=2 ||
                   sheet.Cell(2,11).GetString()!="Đã hoàn tất quy trình trên WMS")
                    throw new Exception("FILTERED_XLSX_FAILED");
            }
            // Regression: legacy Windows regional settings may save a hyphen or
            // dot even when ToString("dd/MM/yyyy") is used. Do not drop those rows.
            var oldCulture=CultureInfo.CurrentCulture;
            try
            {
                var region=(CultureInfo)CultureInfo.GetCultureInfo("de-DE").Clone();
                region.DateTimeFormat.DateSeparator=".";
                CultureInfo.CurrentCulture=region;
                if(LocalStore.FormatHistoryDate(new DateTime(2026,10,15))!="15/10/2026")
                    throw new Exception("HISTORY_FORMAT_DEPENDS_ON_WINDOWS_CULTURE");
                store.AppendHistory(new HistoryRow("15.10.2026","10:10:00","10:10:08",8,
                    "Người thử A","SO33333333","DO33333333","UI_WORKFLOW_COMPLETE"));
                store.AppendHistory(new HistoryRow("15-10-2026","10:20:00","10:20:08",8,
                    "Người thử B","SO44444444","DO44444444","UNCERTAIN_CHECK_WMS"));
                var recovered=new LocalStore(tmp).FilterHistory(
                    new DateTime(2026,10,15),new DateTime(2026,10,15));
                if(recovered.Count!=5 || recovered.Any(x=>x.Date!="15/10/2026") ||
                   !recovered.Any(x=>x.SO=="SO33333333") ||
                   !recovered.Any(x=>x.DO=="DO44444444"))
                    throw new Exception("LEGACY_WINDOWS_DATES_NOT_RECOVERED");
                var recoveredFile=Path.Combine(tmp,"recovered.xlsx");
                store.ExportHistoryXlsx(recoveredFile,new DateTime(2026,10,15),new DateTime(2026,10,15));
                using(var book=new XLWorkbook(recoveredFile))
                    if(book.Worksheet("Lịch sử in tem").LastRowUsed()?.RowNumber()!=6)
                        throw new Exception("RECOVERED_HISTORY_XLSX_MISSING_ROWS");
            }
            finally { CultureInfo.CurrentCulture=oldCulture; }
            // New nullable production metrics must not change or fabricate old records.
            var legacy=store.FilterHistory(new DateTime(2026,10,15),new DateTime(2026,10,15));
            if(legacy.Any(x=>x.SkuCount.HasValue||x.Pcs.HasValue||x.Points.HasValue))
                throw new Exception("LEGACY_METRICS_MUST_STAY_NULL");
            var current=new HistoryRow("16/10/2026","10:00:00","10:00:15",15,
                "Người thử A","SO87654321","DO87654321","UI_WORKFLOW_COMPLETE")
            {ParcelCount=3,SkuCount=null,Pcs=null,Points=null};
            store.AppendHistory(current);
            var today=store.FilterHistory(new DateTime(2026,10,16),new DateTime(2026,10,16));
            if(today.Count!=1 || today[0].ParcelCount!=3 || today[0].Points.HasValue)
                throw new Exception("NEW_FIELD_PERSISTENCE_FAILED");
            var daily=DailyProduction.From(today);
            if(daily.Completed!=1||daily.UniqueDo!=1||daily.Points.HasValue||
                daily.People.Single().MedianSeconds!=15)
                throw new Exception("DAILY_AGGREGATION_INVALID");
            // Duplicate DO completion cannot inflate unique daily DO count.
            var duplicate=current with {Start="11:00:00",End="11:00:20",Seconds=20};
            var dedup=DailyProduction.From([current,duplicate]);
            if(dedup.UniqueDo!=1||dedup.Completed!=2||dedup.Points.HasValue)
                throw new Exception("DUPLICATE_DO_OVERCOUNT");
            var scored=DailyProduction.From([current,current with {DO="DO88888888",Points=12.5m}]);
            if(scored.Points!=12.5m||scored.ScoredAttempts!=1)
                throw new Exception("SCORE_COVERAGE_INVALID");
            var metricsFile=Path.Combine(tmp,"metrics.xlsx");
            store.ExportHistoryXlsx(metricsFile,new DateTime(2026,10,16),new DateTime(2026,10,16));
            using(var book=new XLWorkbook(metricsFile))
            {
                var ws=book.Worksheet("Lịch sử in tem");
                if(ws.Cell(2,9).GetString()!="3"||
                   ws.Cell(2,8).GetString()!="Chưa có dữ liệu"||
                   ws.Cell(2,12).GetString()!="Chưa có dữ liệu")
                    throw new Exception("METRIC_XLSX_MISSING_PLACEHOLDERS");
            }
            store.Trace("TEST","STARTUP_SMOKE","DONE",9,"TARGETS=1");
            var zip=Path.Combine(tmp,"testlogs.zip");
            store.ExportLogs(zip,new DateTime(2026,1,1),new DateTime(2026,12,31));
            using(var archive=ZipFile.OpenRead(zip))
                if(!archive.Entries.Any(e=>e.FullName.StartsWith("logs/")))
                    throw new Exception("DIAGNOSTIC_ZIP_EMPTY");
            // Export+purge: verified ZIP on Desktop, delete only exported
            // technical JSONL. Never delete business history or staff.
            var safeDesktop=Path.Combine(tmp,"desktop");Directory.CreateDirectory(safeDesktop);
            store.Trace("TEST","BEFORE_PURGE","DONE",1,"COUNT=1");
            var report=store.ExportAllLogsToDesktopAndPurge(safeDesktop);
            if(report.ExportedFiles<1||report.ExportedFiles!=report.DeletedFiles||
                !File.Exists(report.Path)||
                Directory.GetFiles(Path.Combine(tmp,"logs"),"*.jsonl").Length!=0)
                throw new Exception("DIAGNOSTIC_VERIFIED_PURGE_FAILED");
            using(var saved=ZipFile.OpenRead(report.Path))
                if(!saved.Entries.Any(e=>e.FullName.StartsWith("logs/")) ||
                   !saved.Entries.Any(e=>e.FullName=="README.txt"))
                    throw new Exception("DIAGNOSTIC_EXPORT_UNREADABLE");
            if(!File.Exists(Path.Combine(tmp,"history.jsonl"))||
               !File.Exists(Path.Combine(tmp,"people.json"))||
               !File.Exists(Path.Combine(tmp,"carton-corrections.jsonl")))
                throw new Exception("DIAGNOSTIC_PURGE_TOUCHED_BUSINESS_DATA");
            store.TraceException("TEST","EXCEPTION_TEST",
                new InvalidOperationException("password=SHOULD_NEVER_APPEAR"));
            var unsafeDest=Path.Combine(tmp,"not_a_directory.txt");
            File.WriteAllText(unsafeDest,"not a folder");
            try
            {
                store.ExportAllLogsToDesktopAndPurge(unsafeDest);
                throw new Exception("INVALID_DESKTOP_WAS_ACCEPTED");
            }
            catch(DirectoryNotFoundException) {}
            if(Directory.GetFiles(Path.Combine(tmp,"logs"),"*.jsonl").Length==0)
                throw new Exception("FAILED_EXPORT_ERASED_SOURCE");
            var protectedLog=File.ReadAllText(Directory.GetFiles(
                Path.Combine(tmp,"logs"),"*.jsonl").Single());
            if(protectedLog.Contains("SHOULD_NEVER_APPEAR",StringComparison.Ordinal))
                throw new Exception("EXCEPTION_MESSAGE_LEAKED");
            store.Trace("TEST","REDACTION_TEST","ERROR",0,"SESSION_SECRET");
            var newLog=string.Join("\n",Directory.GetFiles(Path.Combine(tmp,"logs"),"*.jsonl")
                .Select(File.ReadAllText));
            if(newLog.Contains("SESSION_SECRET",StringComparison.Ordinal) ||
               !newLog.Contains("REDACTED",StringComparison.Ordinal))
                throw new Exception("AUTH_SESSION_MARKER_LEAKED");
            if(!WmsWorkflowJs.Script.Contains("COUNT_BLUR_MISMATCH")||
               !WmsWorkflowJs.Script.Contains("NO")||
               !WmsWorkflowJs.Script.Contains("ĐÓNG GÓI HÀNG CHẴN"))
                throw new Exception("WMS_STATE_CONTRACT_MISSING");
            return 0;
        }
        catch(Exception ex)
        {
            // CI distinguishes a new correction-audit regression from older smoke cases.
            return ex.Message switch
            {
                "CARTON_CORRECTION_WRITE_FAILED" => 51,
                "CARTON_CORRECTION_SECOND_WRITE_FAILED" => 52,
                "CARTON_CORRECTION_RESTART_FAILED" => 53,
                "CARTON_CORRECTION_DATE_FILTER_FAILED" => 54,
                "CARTON_CORRECTION_XLSX_CONTENT_FAILED" => 55,
                "CARTON_XLSX_ROWS" => 56,
                "CARTON_XLSX_HEADER" => 57,
                "CARTON_XLSX_SO" => 58,
                "CARTON_XLSX_QUANTITY" => 59,
                "CARTON_XLSX_REASON" => 60,
                "CARTON_XLSX_TIMESTAMP" => 61,
                "CARTON_XLSX_FORMULA" => 62,
                _ => 1
            };
        }
        finally{try{Directory.Delete(tmp,true);}catch{}}
    }
}
